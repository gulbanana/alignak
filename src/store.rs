//! The plan's SQLite database: read once at startup, then only written, by a thread of its own.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row};
use uuid::Uuid;

use crate::model::edit::{Changes, Record};
use crate::model::*;

/// How long the edits must pause before they are written.
const QUIET: Duration = Duration::from_millis(500);

/// Marks a database as ours, in SQLite's `application_id`: "Algk".
const APPLICATION_ID: i32 = 0x416c_676b;

/// The nth script takes a database from `user_version` n to n + 1. Only ever add to the end.
///
/// Foreign keys are on, so dropping a table to rebuild it would cascade.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql"), include_str!("schema-2.sql")];

const AUGMENTERS: &str = "augmenters";

/// Why there is no plan, in words fit to show the user.
#[derive(Debug)]
pub struct LoadError(String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

impl From<io::Error> for LoadError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<rusqlite::Error> for LoadError {
    fn from(error: rusqlite::Error) -> Self {
        Self(match error {
            // Ours already say what is wrong, and rusqlite would prefix a column number.
            rusqlite::Error::FromSqlConversionFailure(_, _, error) => error.to_string(),
            error => error.to_string(),
        })
    }
}

/// Reads the plan, creating the folder and database if there is none.
///
/// A database that won't load is left as it was.
pub fn load(path: &Path) -> Result<Plan, LoadError> {
    // Not the target of a link, so that a broken one is an error and not a missing file.
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            create(path).inspect_err(|_| drop(fs::remove_file(path)))?;
            return Ok(Plan::default());
        }
        Err(error) => return Err(error.into()),
        // To SQLite this is a valid database, but it was once somebody's plan.
        Ok(file) if file.len() == 0 => return Err(LoadError("the file is empty".into())),
        Ok(_) => {}
    }
    let (mut db, version) = open(path)?;
    check(&db)?;
    migrate(&mut db, version)?;
    Ok(read(&db)?)
}

fn create(path: &Path) -> Result<(), LoadError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(migrate(&mut Connection::open(path)?, 0)?)
}

/// Opens an existing database and returns its version, refusing any we can't use.
fn open(path: &Path) -> Result<(Connection, u32), LoadError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags)?;
    let id: i32 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    if id != APPLICATION_ID {
        return Err(LoadError("the file isn't an Alignak plan".into()));
    }
    let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version as usize > MIGRATIONS.len() {
        return Err(LoadError(
            "the file was saved by a newer version of Alignak".into(),
        ));
    }
    db.pragma_update(None, "foreign_keys", true)?;
    Ok((db, version))
}

fn migrate(db: &mut Connection, from: u32) -> rusqlite::Result<()> {
    for (script, version) in MIGRATIONS.iter().zip(1u32..).skip(from as usize) {
        let transaction = db.transaction()?;
        transaction.execute_batch(script)?;
        transaction.pragma_update(None, "application_id", APPLICATION_ID)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

/// Finds damage that reading would pass over, such as rows missing from an index.
fn check(db: &Connection) -> Result<(), LoadError> {
    let found: String = db.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
    if found != "ok" {
        return Err(LoadError(format!("the file is damaged: {found}")));
    }
    let dangling: Option<String> = db
        .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
        .optional()?;
    match dangling {
        Some(table) => Err(LoadError(format!(
            "the file is damaged: a row of “{table}” refers to one that isn't there"
        ))),
        None => Ok(()),
    }
}

fn read(db: &Connection) -> rusqlite::Result<Plan> {
    let mut plan = Plan::default();
    for_each(db, "part", |row| {
        let part = Part {
            name: row.get("name")?,
            category: row.get("category")?,
            icon: row.get("icon")?,
            game_id: row.get("game_id")?,
        };
        plan.parts.insert(row.get("id")?, part);
        Ok(())
    })?;
    for_each(db, "machine", |row| {
        let machine = Machine {
            name: row.get("name")?,
            plural: row.get("plural")?,
            icon: row.get("icon")?,
            megawatts: row.get("megawatts")?,
            special_output: row.get("special_output")?,
            game_id: row.get("game_id")?,
        };
        plan.machines.insert(row.get("id")?, machine);
        Ok(())
    })?;

    let mut items = BTreeMap::<RecipeId, BTreeMap<_, _>>::new();
    for_each(db, "item", |row| {
        let item = Item {
            part: row.get("part_id")?,
            role: row.get("role")?,
            rate: row.get::<_, Amount>("rate")?.0,
        };
        let recipe = items.entry(row.get("recipe_id")?).or_default();
        recipe.insert(row.get("id")?, item);
        Ok(())
    })?;
    for_each(db, "recipe", |row| {
        let id = row.get("id")?;
        let recipe = Recipe {
            name: row.get("name")?,
            machine: row.get("machine_id")?,
            items: items.remove(&id).unwrap_or_default(),
            game_id: row.get("game_id")?,
        };
        plan.recipes.insert(id, recipe);
        Ok(())
    })?;

    let mut processes = BTreeMap::<FacilityId, BTreeMap<_, _>>::new();
    for_each(db, "process", |row| {
        let process = Process {
            recipe: row.get("recipe_id")?,
            machines: row.get::<_, Amount>("machines")?.0,
            shards: row.get("shards")?,
            amplified: row.get("amplified")?,
        };
        let facility = processes.entry(row.get("facility_id")?).or_default();
        facility.insert(row.get("id")?, process);
        Ok(())
    })?;
    for_each(db, "facility", |row| {
        let id = row.get("id")?;
        let facility = Facility {
            name: row.get("name")?,
            category: row.get("category")?,
            notes: row.get("notes")?,
            processes: processes.remove(&id).unwrap_or_default(),
        };
        plan.facilities.insert(id, facility);
        Ok(())
    })?;

    for_each(db, "transfer", |row| {
        let transfer = Transfer {
            from: row.get("from_id")?,
            to: row.get("to_id")?,
            part: row.get("part_id")?,
            rate: row.get::<_, Amount>("rate")?.0,
        };
        plan.transfers.insert(row.get("id")?, transfer);
        Ok(())
    })?;
    for_each(db, "setting", |row| {
        if row.get::<_, String>("key")? == AUGMENTERS {
            plan.augmenters = row.get::<_, Count>("value")?.0;
        }
        Ok(())
    })?;
    Ok(plan)
}

fn for_each(
    db: &Connection,
    table: &str,
    mut read: impl FnMut(&Row) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    let mut statement = db.prepare(&format!("SELECT * FROM {table}"))?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        read(row)?;
    }
    Ok(())
}

/// Writes the changed records in one transaction, or nothing.
///
/// Opening the file each time means that one which was moved or deleted is an error. A connection
/// kept open would go on writing to it.
fn write(path: &Path, plan: &Plan, changes: &Changes) -> Result<(), LoadError> {
    let (mut db, _) = open(path)?;
    let transaction = db.transaction()?;
    // So that rows can be written in any order. It lasts until the commit.
    transaction.pragma_update(None, "defer_foreign_keys", true)?;
    for record in changes.iter() {
        write_record(&transaction, plan, record)?;
    }
    Ok(transaction.commit()?)
}

fn write_record(db: &Connection, plan: &Plan, record: Record) -> rusqlite::Result<()> {
    match record {
        Record::Part(id) => match plan.parts.get(&id) {
            Some(part) => put(
                db,
                "part",
                &id,
                &[
                    ("name", &part.name),
                    ("category", &part.category),
                    ("icon", &part.icon.as_deref()),
                    ("game_id", &part.game_id),
                ],
            ),
            None => delete(db, "part", &id),
        },
        Record::Machine(id) => match plan.machines.get(&id) {
            Some(machine) => put(
                db,
                "machine",
                &id,
                &[
                    ("name", &machine.name),
                    ("plural", &machine.plural),
                    ("icon", &machine.icon.as_deref()),
                    ("megawatts", &machine.megawatts),
                    ("special_output", &machine.special_output),
                    ("game_id", &machine.game_id),
                ],
            ),
            None => delete(db, "machine", &id),
        },
        Record::Recipe(id) => match plan.recipes.get(&id) {
            Some(recipe) => put(
                db,
                "recipe",
                &id,
                &[
                    ("name", &recipe.name),
                    ("machine_id", &recipe.machine),
                    ("game_id", &recipe.game_id),
                ],
            ),
            None => delete(db, "recipe", &id),
        },
        Record::Item(recipe_id, id) => {
            let recipe = plan.recipes.get(&recipe_id);
            match recipe.and_then(|recipe| recipe.items.get(&id)) {
                Some(item) => put(
                    db,
                    "item",
                    &id,
                    &[
                        ("recipe_id", &recipe_id),
                        ("part_id", &item.part),
                        ("role", &item.role),
                        ("rate", &item.rate),
                    ],
                ),
                None => delete(db, "item", &id),
            }
        }
        Record::Facility(id) => match plan.facilities.get(&id) {
            Some(facility) => put(
                db,
                "facility",
                &id,
                &[
                    ("name", &facility.name),
                    ("category", &facility.category),
                    ("notes", &facility.notes),
                ],
            ),
            None => delete(db, "facility", &id),
        },
        Record::Process(facility_id, id) => {
            let facility = plan.facilities.get(&facility_id);
            match facility.and_then(|facility| facility.processes.get(&id)) {
                Some(process) => put(
                    db,
                    "process",
                    &id,
                    &[
                        ("facility_id", &facility_id),
                        ("recipe_id", &process.recipe),
                        ("machines", &process.machines),
                        ("shards", &process.shards),
                        ("amplified", &process.amplified),
                    ],
                ),
                None => delete(db, "process", &id),
            }
        }
        Record::Transfer(id) => match plan.transfers.get(&id) {
            Some(transfer) => put(
                db,
                "transfer",
                &id,
                &[
                    ("from_id", &transfer.from),
                    ("to_id", &transfer.to),
                    ("part_id", &transfer.part),
                    ("rate", &transfer.rate),
                ],
            ),
            None => delete(db, "transfer", &id),
        },
        Record::Augmenters => db
            .execute(
                "INSERT INTO setting (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                (AUGMENTERS, plan.augmenters.to_string()),
            )
            .map(drop),
    }
}

/// Inserts or updates one row. Never `INSERT OR REPLACE`, which would delete the row's children.
fn put(
    db: &Connection,
    table: &str,
    id: &dyn ToSql,
    columns: &[(&str, &dyn ToSql)],
) -> rusqlite::Result<()> {
    let list = |each: fn(&str) -> String| {
        let columns: Vec<_> = columns.iter().map(|(name, _)| each(name)).collect();
        columns.join(", ")
    };
    let sql = format!(
        "INSERT INTO {table} (id, {}) VALUES (?, {}) ON CONFLICT (id) DO UPDATE SET {}",
        list(str::to_owned),
        list(|_| "?".into()),
        list(|name| format!("{name} = excluded.{name}")),
    );
    let values: Vec<_> = [id]
        .into_iter()
        .chain(columns.iter().map(|&(_, value)| value))
        .collect();
    db.prepare_cached(&sql)?.execute(&*values).map(drop)
}

/// Deletes one row, which may have gone already along with its parent.
fn delete(db: &Connection, table: &str, id: &dyn ToSql) -> rusqlite::Result<()> {
    db.prepare_cached(&format!("DELETE FROM {table} WHERE id = ?"))?
        .execute([id])
        .map(drop)
}

fn invalid(message: String) -> FromSqlError {
    FromSqlError::Other(message.into())
}

macro_rules! ids_as_text {
    ($($id:ident),*) => {$(
        impl ToSql for $id {
            fn to_sql(&self, value: Assign) -> rusqlite::Result<()> {
                self.0.to_string().to_sql(value)
            }
        }

        impl FromSql for $id {
            fn column_result(value: ValueRef) -> FromSqlResult<Self> {
                let text = value.as_str()?;
                // Written any other way, saving it would add a second row.
                match Uuid::parse_str(text) {
                    Ok(id) if id.to_string() == text => Ok(Self(id)),
                    _ => Err(invalid(format!("“{text}” isn't a valid ID"))),
                }
            }
        }
    )*};
}

ids_as_text!(
    PartId, MachineId, RecipeId, ItemId, FacilityId, ProcessId, TransferId
);

macro_rules! names {
    ($type:ident { $($variant:ident = $name:literal),* }) => {
        impl ToSql for $type {
            fn to_sql(&self, value: Assign) -> rusqlite::Result<()> {
                match self { $(Self::$variant => $name),* }.to_sql(value)
            }
        }

        impl FromSql for $type {
            fn column_result(value: ValueRef) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($name => Ok(Self::$variant),)*
                    other => Err(invalid(format!("“{other}” isn't a known value"))),
                }
            }
        }
    };
}

names!(SpecialOutput { Power = "power", Transport = "transport", Coupons = "coupons" });
names!(Role { Ingredient = "ingredient", Product = "product", Byproduct = "byproduct" });

/// A number that [`Plan::apply`] would accept.
struct Amount(f64);

impl FromSql for Amount {
    fn column_result(value: ValueRef) -> FromSqlResult<Self> {
        match value.as_f64()? {
            amount if amount.is_finite() && amount >= 0.0 => Ok(Self(amount)),
            other => Err(invalid(format!("{other} is out of range"))),
        }
    }
}

/// A whole number stored as text, as settings are.
struct Count(u32);

impl FromSql for Count {
    fn column_result(value: ValueRef) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        let count = text.parse();
        count
            .map(Self)
            .map_err(|_| invalid(format!("“{text}” isn't a valid number")))
    }
}

/// Saves the plan in the background, once the edits pause. Dropping it saves what is left.
pub struct Saver(Option<(Sender<Message>, JoinHandle<()>)>);

enum Message {
    /// The plan after some edits, and what they changed.
    Save(Plan, Changes),
    /// Save now. The sender is dropped once that is done.
    Flush(Sender<()>),
}

impl Saver {
    /// `on_save` hears of every save and every failure, on the writer's thread. It must not wait
    /// for the thread that calls [`flush`](Self::flush), which is itself waiting.
    pub fn new(path: &Path, on_save: impl Fn(Result<(), String>) + Send + 'static) -> Self {
        let path = path.to_owned();
        let write = move |plan: &Plan, changes: &Changes| {
            write(&path, plan, changes).map_err(|error| error.to_string())
        };
        Self::start(QUIET, write, on_save)
    }

    /// Saves nothing, for headless runs and tests.
    pub fn none() -> Self {
        Self(None)
    }

    fn start(
        quiet: Duration,
        write: impl Fn(&Plan, &Changes) -> Result<(), String> + Send + 'static,
        on_save: impl Fn(Result<(), String>) + Send + 'static,
    ) -> Self {
        let (messages, received) = mpsc::channel();
        let thread = thread::spawn(move || run(&received, quiet, write, on_save));
        Self(Some((messages, thread)))
    }

    /// Sends a copy of the plan to be saved, and returns at once.
    pub fn save(&self, plan: &Plan, changes: Changes) {
        if let Some((messages, _)) = &self.0
            && !changes.is_empty()
        {
            // Only a panic in `on_save` ends the thread early.
            let _ = messages.send(Message::Save(plan.clone(), changes));
        }
    }

    /// Saves whatever is outstanding now, and waits for it. Later edits are saved as usual.
    pub fn flush(&self) {
        if let Some((messages, _)) = &self.0 {
            let (done, wait) = mpsc::channel();
            let _ = messages.send(Message::Flush(done));
            let _ = wait.recv();
        }
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        if let Some((messages, thread)) = self.0.take() {
            drop(messages);
            let _ = thread.join();
        }
    }
}

fn run(
    messages: &Receiver<Message>,
    quiet: Duration,
    write: impl Fn(&Plan, &Changes) -> Result<(), String>,
    on_save: impl Fn(Result<(), String>),
) {
    let mut plan = Plan::default();
    let mut unsaved = Changes::default();
    let mut open = true;
    while open {
        // After a failure this waits too, because only an edit or quitting is worth another try.
        let mut next = messages.recv().map_err(|_| RecvTimeoutError::Disconnected);
        let mut flushing = None;
        loop {
            match next {
                Ok(Message::Save(newer, changes)) => {
                    plan = newer;
                    unsaved.merge(changes);
                    next = messages.recv_timeout(quiet);
                }
                Ok(Message::Flush(done)) => {
                    flushing = Some(done);
                    break;
                }
                Err(error) => {
                    open = error == RecvTimeoutError::Timeout;
                    break;
                }
            }
        }
        if !unsaved.is_empty() {
            let saved = catch_unwind(AssertUnwindSafe(|| write(&plan, &unsaved)))
                .unwrap_or_else(|_| Err("something went wrong in Alignak".into()));
            if saved.is_ok() {
                unsaved = Changes::default();
            }
            on_save(saved);
        }
        drop(flushing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::model::edit::{Edit, PartEdit};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Longer than any test, so that only finishing saves.
    const NEVER: Duration = Duration::from_secs(3600);
    /// Longer than any save takes, so that a hang fails instead.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// A folder that goes when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let n = COUNT.fetch_add(1, Ordering::Relaxed);
            let name = format!("alignak-test-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn db(&self) -> PathBuf {
            self.0.join("alignak.db")
        }

        /// A database holding the plan.
        fn with(plan: &Plan) -> Self {
            let folder = Self::new();
            load(&folder.db()).unwrap();
            write(&folder.db(), plan, &everything(plan)).unwrap();
            folder
        }

        fn files(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        }

        /// Runs SQL that the app never would.
        fn tamper(&self, sql: &str) {
            let db = Connection::open(self.db()).unwrap();
            db.pragma_update(None, "foreign_keys", false).unwrap();
            db.execute_batch(sql).unwrap();
        }

        /// Checks that the file won't load and isn't altered, and returns the reason.
        fn refused(&self) -> String {
            let before = fs::read(self.db()).unwrap();
            let reason = load(&self.db()).unwrap_err().to_string();
            assert_eq!(fs::read(self.db()).unwrap(), before, "{reason}");
            assert_eq!(self.files(), ["alignak.db"], "{reason}");
            reason
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn everything(plan: &Plan) -> Changes {
        let recipes = plan.recipes.iter().flat_map(|(&id, recipe)| {
            let items = recipe.items.keys().map(move |&item| Record::Item(id, item));
            items.chain([Record::Recipe(id)])
        });
        let facilities = plan.facilities.iter().flat_map(|(&id, facility)| {
            let processes = facility.processes.keys();
            let processes = processes.map(move |&process| Record::Process(id, process));
            processes.chain([Record::Facility(id)])
        });
        plan.parts
            .keys()
            .map(|&id| Record::Part(id))
            .chain(plan.machines.keys().map(|&id| Record::Machine(id)))
            .chain(recipes)
            .chain(facilities)
            .chain(plan.transfers.keys().map(|&id| Record::Transfer(id)))
            .chain([Record::Augmenters])
            .collect()
    }

    /// A saver on a real file, and what it reported.
    fn saver(path: &Path, quiet: Duration) -> (Saver, Receiver<Result<(), String>>) {
        let path = path.to_owned();
        let (reports, reported) = mpsc::channel();
        let saver = Saver::start(
            quiet,
            move |plan, changes| write(&path, plan, changes).map_err(|error| error.to_string()),
            move |saved| reports.send(saved).unwrap(),
        );
        (saver, reported)
    }

    fn rename(plan: &mut Plan, name: &str) -> Changes {
        let edit = PartEdit::Name(name.into());
        plan.apply(Edit::Part(fixtures::main::SCREWS, edit))
            .unwrap()
    }

    #[test]
    fn a_missing_file_is_created_with_its_folder() {
        let folder = Folder::new();
        let path = folder.0.join("new/folder/alignak.db");
        assert_eq!(load(&path).unwrap(), Plan::default());
        assert!(path.exists());
        assert_eq!(load(&path).unwrap(), Plan::default());
    }

    #[test]
    fn a_file_that_cannot_be_created_is_an_error() {
        let folder = Folder::new();
        fs::write(folder.db(), "in the way").unwrap();
        load(&folder.db().join("alignak.db")).unwrap_err();
        assert_eq!(fs::read(folder.db()).unwrap(), b"in the way");
    }

    #[test]
    fn every_column_survives() {
        let mut plan = fixtures::main::plan();
        plan.augmenters = u32::MAX;
        for (n, part) in (0..).zip(plan.parts.values_mut()) {
            part.name = "Süßstoff 'x'; -- \"\0\n鉄".into();
            part.icon = Some((0..n).collect());
        }
        let outputs = [
            None,
            Some(SpecialOutput::Power),
            Some(SpecialOutput::Transport),
            Some(SpecialOutput::Coupons),
        ];
        for (machine, output) in plan.machines.values_mut().zip(outputs) {
            machine.plural = "Plural".into();
            machine.icon = output.map(|_| [0, 255].into());
            machine.megawatts = i32::MIN;
            machine.special_output = output;
        }
        let facility = plan.facilities.values_mut().next().unwrap();
        facility.notes = "two\nlines".into();
        for process in facility.processes.values_mut() {
            process.machines = 0.1 + 0.2;
            process.shards = u32::MAX;
            process.amplified = true;
        }
        let rates = [f64::MAX, f64::MIN_POSITIVE, 1.0 / 3.0, 1e15];
        for (transfer, rate) in plan.transfers.values_mut().zip(rates) {
            transfer.rate = rate;
        }
        assert_eq!(load(&Folder::with(&plan).db()).unwrap(), plan);
    }

    #[test]
    fn every_edit_can_be_saved_and_loaded() {
        for (name, mut plan) in fixtures::all() {
            let folder = Folder::with(&plan);
            assert_eq!(load(&folder.db()).unwrap(), plan, "{name}");
            for edit in fixtures::every_edit(&plan) {
                let step = format!("{name}: {edit:?}");
                let changes = plan.apply(edit).expect(&step);
                write(&folder.db(), &plan, &changes).expect(&step);
                assert_eq!(load(&folder.db()).unwrap(), plan, "{step}");
            }
        }
    }

    #[test]
    fn edits_can_be_saved_together() {
        for (name, mut plan) in fixtures::all() {
            let folder = Folder::with(&plan);
            let (saver, reported) = saver(&folder.db(), NEVER);
            for edit in fixtures::every_edit(&plan) {
                let changes = plan.apply(edit).unwrap();
                saver.save(&plan, changes);
            }
            drop(saver);
            assert_eq!(reported.iter().collect::<Vec<_>>(), [Ok(())], "{name}");
            assert_eq!(load(&folder.db()).unwrap(), plan, "{name}");
        }
    }

    #[test]
    fn an_unreported_change_fails_and_writes_nothing() {
        let before = fixtures::main::plan();
        let folder = Folder::with(&before);
        let mut plan = before.clone();
        let part = Record::Part(fixtures::main::SCREWS);
        plan.apply(Edit::Delete(part)).unwrap();
        let error = write(&folder.db(), &plan, &[part].into_iter().collect()).unwrap_err();
        assert_eq!(error.to_string(), "FOREIGN KEY constraint failed");
        assert_eq!(load(&folder.db()).unwrap(), before);
    }

    #[test]
    fn files_that_are_not_plans_are_refused() {
        let folder = Folder::new();
        for (contents, reason) in [
            (&b""[..], "the file is empty"),
            (b"not a database", "file is not a database"),
            (&[7; 5000], "file is not a database"),
        ] {
            fs::write(folder.db(), contents).unwrap();
            assert_eq!(folder.refused(), reason);
        }
        for sql in [
            "CREATE TABLE part (id TEXT)",
            "CREATE TABLE part (id TEXT); PRAGMA user_version = 1",
        ] {
            fs::remove_file(folder.db()).unwrap();
            folder.tamper(sql);
            assert_eq!(folder.refused(), "the file isn't an Alignak plan");
        }
    }

    #[test]
    fn a_plan_from_before_game_ids_is_brought_up_to_date() {
        let folder = Folder::new();
        let db = Connection::open(folder.db()).unwrap();
        db.execute_batch(MIGRATIONS[0]).unwrap();
        db.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        let id = Uuid::from_u128(1).to_string();
        let sql = "INSERT INTO part (id, name, category) VALUES (?, 'Wire', 'Wires')";
        db.execute(sql, [&id]).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        db.close().unwrap();

        let mut plan = load(&folder.db()).unwrap();
        let id = PartId(Uuid::from_u128(1));
        assert_eq!(plan.parts[&id].name, "Wire");
        assert_eq!(plan.parts[&id].game_id, None);
        let edit = Edit::Part(id, PartEdit::GameId("Desc_Wire_C".into()));
        let changes = plan.apply(edit).unwrap();
        write(&folder.db(), &plan, &changes).unwrap();
        assert_eq!(load(&folder.db()).unwrap(), plan);
    }

    #[test]
    fn a_newer_version_is_refused() {
        let folder = Folder::with(&fixtures::main::plan());
        folder.tamper("PRAGMA user_version = 99");
        let reason = "the file was saved by a newer version of Alignak";
        assert_eq!(folder.refused(), reason);
        let plan = Plan::default();
        let error = write(&folder.db(), &plan, &everything(&plan)).unwrap_err();
        assert_eq!(error.to_string(), reason);
    }

    #[test]
    fn a_damaged_plan_is_refused() {
        let folder = Folder::with(&fixtures::main::plan());
        let whole = fs::read(folder.db()).unwrap();
        fs::write(folder.db(), &whole[..whole.len() / 2]).unwrap();
        folder.refused();
        // Every page in turn, after the header.
        for page in (4096..whole.len()).step_by(4096) {
            let mut damaged = whole.clone();
            damaged[page..page + 4096].fill(0);
            fs::write(folder.db(), &damaged).unwrap();
            folder.refused();
        }
    }

    #[test]
    fn values_the_app_would_not_write_are_refused() {
        let plan = fixtures::main::plan();
        for (sql, reason) in [
            ("UPDATE transfer SET id = 'x' WHERE rate = 8", "“x”"),
            ("UPDATE transfer SET id = '{' || id || '}'", "valid ID"),
            ("UPDATE process SET shards = 5000000000", "5000000000"),
            ("UPDATE process SET shards = -1", "-1"),
            ("UPDATE machine SET megawatts = 5000000000", "5000000000"),
            ("UPDATE item SET rate = 9e999", "inf"),
            ("UPDATE transfer SET rate = -1", "-1"),
            ("UPDATE setting SET value = 'lots'", "“lots”"),
            ("DELETE FROM recipe", "refers to one"),
            ("DROP TABLE transfer", "no such table"),
        ] {
            let folder = Folder::with(&plan);
            folder.tamper(&format!("PRAGMA ignore_check_constraints = ON; {sql}"));
            let found = folder.refused();
            assert!(found.contains(reason), "{sql}: {found}");
        }
    }

    #[test]
    fn a_pause_saves() {
        let mut plan = fixtures::main::plan();
        let folder = Folder::with(&plan);
        let (saver, reported) = saver(&folder.db(), Duration::from_millis(1));
        for name in ["one", "two"] {
            let changes = rename(&mut plan, name);
            saver.save(&plan, changes);
            assert_eq!(reported.recv_timeout(PATIENCE), Ok(Ok(())));
            assert_eq!(load(&folder.db()).unwrap(), plan);
        }
        assert_eq!(folder.files(), ["alignak.db"]);
    }

    #[test]
    fn a_burst_is_saved_once_when_finishing() {
        let mut plan = fixtures::main::plan();
        let folder = Folder::with(&plan);
        let (saver, reported) = saver(&folder.db(), NEVER);
        for n in 0..50 {
            let changes = rename(&mut plan, &format!("name {n}"));
            saver.save(&plan, changes);
        }
        drop(saver);
        assert_eq!(reported.iter().collect::<Vec<_>>(), [Ok(())]);
        assert_eq!(load(&folder.db()).unwrap(), plan);
        assert_eq!(folder.files(), ["alignak.db"]);
    }

    #[test]
    fn a_flush_saves_now_and_later_edits_still_save() {
        let mut plan = fixtures::main::plan();
        let folder = Folder::with(&plan);
        let (saver, reported) = saver(&folder.db(), NEVER);
        saver.flush();
        for name in ["one", "two"] {
            let changes = rename(&mut plan, name);
            saver.save(&plan, changes);
            saver.flush();
            assert_eq!(reported.try_recv(), Ok(Ok(())));
            assert_eq!(load(&folder.db()).unwrap(), plan);
        }
        assert!(reported.try_recv().is_err());
    }

    #[test]
    fn no_changes_save_nothing() {
        let folder = Folder::with(&Plan::default());
        let (saver, reported) = saver(&folder.db(), Duration::ZERO);
        saver.save(&fixtures::main::plan(), Changes::default());
        drop(saver);
        assert_eq!(reported.iter().count(), 0);
        Saver::none().save(&fixtures::main::plan(), Changes::default());
    }

    #[test]
    fn a_failed_save_is_kept_for_the_next_edit() {
        let mut plan = fixtures::main::plan();
        let folder = Folder::with(&plan);
        let (saver, reported) = saver(&folder.db(), Duration::from_millis(1));
        let elsewhere = folder.0.join("elsewhere");
        fs::rename(folder.db(), &elsewhere).unwrap();
        let changes = rename(&mut plan, "kept");
        saver.save(&plan, changes);
        assert!(reported.recv_timeout(PATIENCE).unwrap().is_err());
        assert!(!folder.db().exists());

        fs::rename(&elsewhere, folder.db()).unwrap();
        let changes = plan.apply(Edit::Augmenters(4)).unwrap();
        saver.save(&plan, changes);
        assert_eq!(reported.recv_timeout(PATIENCE), Ok(Ok(())));
        assert_eq!(load(&folder.db()).unwrap(), plan);
    }

    #[test]
    fn a_failed_save_is_tried_once_more_when_finishing() {
        for fixed in [true, false] {
            let mut plan = fixtures::main::plan();
            let folder = Folder::with(&plan);
            let (saver, reported) = saver(&folder.db(), Duration::from_millis(1));
            let elsewhere = folder.0.join("elsewhere");
            fs::rename(folder.db(), &elsewhere).unwrap();
            let changes = rename(&mut plan, "kept");
            saver.save(&plan, changes);
            assert!(reported.recv_timeout(PATIENCE).unwrap().is_err());

            if fixed {
                fs::rename(&elsewhere, folder.db()).unwrap();
            }
            drop(saver);
            let last: Vec<_> = reported.iter().map(|saved| saved.is_ok()).collect();
            assert_eq!(last, [fixed]);
            if fixed {
                assert_eq!(load(&folder.db()).unwrap(), plan);
            }
        }
    }

    #[test]
    fn a_panic_is_a_failed_save() {
        let (reports, reported) = mpsc::channel();
        let write = |plan: &Plan, _: &Changes| match plan.augmenters {
            1 => panic!("on purpose"),
            _ => Ok(()),
        };
        let saver = Saver::start(Duration::from_millis(1), write, move |saved| {
            reports.send(saved).unwrap();
        });
        let mut plan = Plan::default();
        for (count, ok) in [(1, false), (2, true)] {
            let changes = plan.apply(Edit::Augmenters(count)).unwrap();
            saver.save(&plan, changes);
            assert_eq!(reported.recv_timeout(PATIENCE).unwrap().is_ok(), ok);
        }
        drop(saver);
        assert_eq!(reported.iter().count(), 0);
    }
}
