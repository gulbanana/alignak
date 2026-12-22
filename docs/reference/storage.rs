//! Working spike for "Storage" in docs/architecture.md: upserts, deferred keys, ID order, a writer
//! thread that merges quick edits, and a damaged file. Ran with rusqlite 0.44 and uuid 1.30.
use rusqlite::{Connection, params};
use std::{collections::{BTreeMap, BTreeSet}, sync::mpsc, thread, time::Duration};
use uuid::Uuid;

const SCHEMA: &str = include_str!("schema.sql");
fn db() -> Connection { let c = Connection::open_in_memory().unwrap(); c.execute_batch("PRAGMA foreign_keys = ON").unwrap(); c.execute_batch(SCHEMA).unwrap(); c }
fn count(c: &Connection, t: &str) -> i64 { c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap() }

#[derive(Clone, Default)] struct Plan { parts: BTreeMap<Uuid, String> }
type Changes = BTreeSet<Uuid>;

/// Every edit sends a snapshot and what it touched; a pause in the edits writes them all at once.
fn writer(mut c: Connection, quiet: Duration, saved: mpsc::Sender<usize>) -> (mpsc::Sender<(Plan, Changes)>, thread::JoinHandle<Connection>) {
    let (tx, rx) = mpsc::channel::<(Plan, Changes)>();
    let h = thread::spawn(move || {
        while let Ok((mut plan, mut changes)) = rx.recv() {
            while let Ok((p, more)) = rx.recv_timeout(quiet) { plan = p; changes.extend(more); }
            let t = c.transaction().unwrap();
            t.execute_batch("PRAGMA defer_foreign_keys = ON").unwrap();
            for id in &changes {
                match plan.parts.get(id) {
                    Some(name) => t.execute("INSERT INTO part (id, name, category) VALUES (?1, ?2, '') ON CONFLICT (id) DO UPDATE SET name = excluded.name", params![id.to_string(), name]).unwrap(),
                    None => t.execute("DELETE FROM part WHERE id = ?1", [id.to_string()]).unwrap(),
                };
            }
            t.commit().unwrap();
            saved.send(changes.len()).unwrap();
        }
        c
    });
    (tx, h)
}

fn main() {
    let c = db();
    c.execute_batch("INSERT INTO recipe VALUES ('r','A',NULL); INSERT INTO item VALUES ('i','r',NULL,'product',1.0);").unwrap();
    c.execute_batch("INSERT INTO recipe VALUES ('r','B',NULL) ON CONFLICT (id) DO UPDATE SET name = excluded.name").unwrap();
    println!("after ON CONFLICT upsert of the recipe: {} item", count(&c, "item"));
    c.execute_batch("INSERT OR REPLACE INTO recipe VALUES ('r','C',NULL)").unwrap();
    println!("after INSERT OR REPLACE of the recipe:  {} item", count(&c, "item"));

    c.execute_batch("BEGIN; PRAGMA defer_foreign_keys = ON; INSERT INTO item VALUES ('j','r','p','product',1.0); INSERT INTO part VALUES ('p','P','',NULL); COMMIT;").unwrap();
    println!("child before parent in one transaction: ok");
    let bad = c.execute_batch("BEGIN; PRAGMA defer_foreign_keys = ON; DELETE FROM part WHERE id = 'p'; COMMIT;");
    println!("deleting a part still in use: {}", bad.unwrap_err()); c.execute_batch("ROLLBACK").unwrap();
    println!("defer_foreign_keys after the transaction: {}", c.query_row("PRAGMA defer_foreign_keys", [], |r| r.get::<_, i64>(0)).unwrap());

    let ids: Vec<String> = (0..100_000).map(|_| Uuid::now_v7().to_string()).collect();
    println!("100k UUIDv7 made in a row sort in creation order as text: {}", ids.is_sorted());

    let (saved_tx, saved) = mpsc::channel();
    let (tx, h) = writer(db(), Duration::from_millis(500), saved_tx);
    let mut plan = Plan::default(); let id = Uuid::now_v7();
    for n in 0..50 { plan.parts.insert(id, format!("name {n}")); tx.send((plan.clone(), [id].into())).unwrap(); thread::sleep(Duration::from_millis(5)); }
    let start = std::time::Instant::now(); drop(tx); let c = h.join().unwrap();
    println!("50 quick edits: {} save; quit flushed in {:?}; stored {:?}", saved.iter().count(), start.elapsed(), c.query_row("SELECT name FROM part", [], |r| r.get::<_, String>(0)).unwrap());

    let p = std::env::temp_dir().join(format!("alignak-damaged-{}.db", std::process::id())); std::fs::write(&p, b"not a database, but the user's only copy").unwrap();
    let c = Connection::open(&p).unwrap(); let e = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)); drop(c);
    println!("damaged file: {:?}; untouched: {}", e.unwrap_err().to_string(), std::fs::read(&p).unwrap() == b"not a database, but the user's only copy"); std::fs::remove_file(&p).unwrap();
}
