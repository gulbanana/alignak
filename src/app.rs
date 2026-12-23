//! All state, and the only ways to change it.

use std::collections::BTreeSet;
use std::path::PathBuf;

use rune::prefs::Prefs;
use rune::task::{self, Reply};
use rune::{
    FileDialogOptions, Key, KeyEvent, PointerButton, Tx, Waker, WindowEvent, WindowPlacement,
};
use rune_kit::ComboboxState;
use uuid::Uuid;

use crate::game;
use crate::model::edit::{Changes, Edit, MachineEdit, PartEdit, Record};
use crate::model::{FacilityId, MachineId, PartId, Plan, Png, RecipeId};
use crate::store::Saver;
use crate::ui::field::{Draft, FieldId};
use crate::ui::icons::Icons;

pub const NAME: &str = "Alignak";

const COLLAPSED: &str = "collapsed";
const PLACEMENT: &str = "window";
const GAME: &str = "game";

pub struct App {
    pub plan: Plan,
    pub icons: Icons,
    /// The text field being edited, or edited last. See [`App::live_draft`].
    pub draft: Option<Draft>,
    /// The draft before that, until Rune has finished moving focus from one to the other.
    leaving: Option<Draft>,
    /// The dropdown opened last.
    pub menu: Option<Menu>,
    /// The key of the grid that has keyboard focus.
    pub focused_grid: Option<String>,
    pub confirming_delete: bool,
    /// Why the last file picked for a part or machine didn't become its icon.
    pub icon_error: Option<(Record, String)>,
    /// How the last import from the game is going, or went.
    pub import: Import,
    /// Where the game was last imported from, or was found. The folder dialog starts there.
    pub game: Option<PathBuf>,
    /// Saves nothing until `main` replaces it.
    pub saver: Saver,
    /// Why the last save failed, until one succeeds.
    pub save_error: Option<String>,
    /// Shown instead of the app, so that nothing can be edited or saved.
    pub load_failure: Option<LoadFailure>,
    /// Show the widget gallery instead of a page. Only a scene sets this.
    pub gallery: bool,
    page: Page,
    history: History,
    collapsed: BTreeSet<(Tab, String)>,
    prefs: Prefs,
    placement: Option<WindowPlacement>,
    /// See [`App::press_tab`].
    pub window_drag: WindowDrag,
    title: String,
    waker: Option<Waker>,
}

/// How far the window has moved since the mouse button last went down. Positions are in pixels.
#[derive(Default)]
pub struct WindowDrag {
    position: Option<(i32, i32)>,
    pressed_at: Option<(i32, i32)>,
    /// The furthest it has been from `pressed_at`, so that dragging it back is still a drag.
    furthest: f64,
}

impl WindowDrag {
    /// A click may move the window this many points, as easily happens on a trackpad. It is also
    /// how far Rune lets the pointer move in a click.
    const SLOP: f64 = 4.0;

    pub fn press(&mut self) {
        self.pressed_at = self.position;
        self.furthest = 0.0;
    }

    pub fn moved(&mut self, position: (i32, i32)) {
        self.position = Some(position);
        let (from_x, from_y) = *self.pressed_at.get_or_insert(position);
        let (x, y) = (position.0 - from_x, position.1 - from_y);
        self.furthest = self.furthest.max(f64::from(x).hypot(f64::from(y)));
    }

    /// Whether it was more than a click, on a screen with this many pixels to a point.
    pub fn is_drag(&self, scale: f64) -> bool {
        self.furthest > Self::SLOP * scale
    }
}

/// An import from the game. Its result shows until the user goes to another page.
#[derive(Default)]
pub enum Import {
    #[default]
    None,
    Running(Reply<Result<game::Import, String>>),
    Done(String),
    Failed(String),
}

pub struct Menu {
    pub key: String,
    pub state: ComboboxState,
}

pub struct LoadFailure {
    pub path: String,
    pub reason: String,
}

#[derive(Default)]
struct History {
    back: Vec<Page>,
    forward: Vec<Page>,
}

/// What the window shows, including the selected item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Facilities(Option<FacilityId>),
    Recipes(Option<RecipeId>),
    Parts(Option<PartId>),
    Machines(Option<MachineId>),
    Statistics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    Facilities,
    Recipes,
    Parts,
    Machines,
    Statistics,
}

/// IDs are made here because the model may not read the clock.
pub fn new_id() -> Uuid {
    Uuid::now_v7()
}

impl App {
    pub fn new(plan: Plan, prefs: Prefs) -> Self {
        let collapsed: Vec<[String; 2]> = prefs.get(COLLAPSED).unwrap_or_default();
        let collapsed = collapsed.into_iter().filter_map(|[tab, category]| {
            let tab = Tab::ALL.into_iter().find(|t| t.title() == tab)?;
            Some((tab, category))
        });
        Self {
            plan,
            icons: Icons::default(),
            draft: None,
            leaving: None,
            menu: None,
            focused_grid: None,
            confirming_delete: false,
            icon_error: None,
            import: Import::None,
            game: prefs.get::<String>(GAME).map(PathBuf::from),
            saver: Saver::none(),
            save_error: None,
            load_failure: None,
            gallery: false,
            page: Page::Facilities(None),
            history: History::default(),
            collapsed: collapsed.collect(),
            prefs,
            placement: None,
            window_drag: WindowDrag::default(),
            title: String::new(),
            waker: None,
        }
    }

    /// An app that only says why there is no plan. It has no saver, so it can't harm the file.
    pub fn failed(path: String, reason: String, prefs: Prefs) -> Self {
        Self {
            load_failure: Some(LoadFailure { path, reason }),
            ..Self::new(Plan::default(), prefs)
        }
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// Makes one change to the plan.
    pub fn edit(&mut self, edit: Edit) {
        self.edit_all([edit]);
    }

    /// Makes several changes to the plan and saves them together. Every change goes through here.
    /// Returns what they altered.
    ///
    /// An edit the plan refuses is dropped: it can only be a late one, for something just deleted.
    pub fn edit_all(&mut self, edits: impl IntoIterator<Item = Edit>) -> Changes {
        let mut changes = Changes::default();
        for edit in edits {
            if let Ok(more) = self.plan.apply(edit) {
                changes.merge(more);
            }
        }
        if changes.is_empty() {
            return changes;
        }
        self.icons.refresh(&self.plan, changes.iter());
        if !self.page.exists(&self.plan) {
            self.leave();
            self.page = self.page.tab().page();
        }
        self.saver.save(&self.plan, changes.clone());
        changes
    }

    /// Hears how each save went.
    pub fn saved(&mut self, result: Result<(), String>) {
        self.save_error = result.err();
    }

    /// Adds an item to a page's list and selects it.
    pub fn add(&mut self, tab: Tab) {
        let id = new_id();
        let (edit, page) = match tab {
            Tab::Facilities => {
                let id = FacilityId(id);
                (Edit::AddFacility(id), Page::Facilities(Some(id)))
            }
            Tab::Recipes => (
                Edit::AddRecipe(RecipeId(id)),
                Page::Recipes(Some(RecipeId(id))),
            ),
            Tab::Parts => (Edit::AddPart(PartId(id)), Page::Parts(Some(PartId(id)))),
            Tab::Machines => {
                let id = MachineId(id);
                (Edit::AddMachine(id), Page::Machines(Some(id)))
            }
            Tab::Statistics => return,
        };
        self.edit(edit);
        self.go(page);
    }

    /// Shows a page. Every change of page or selection the user makes goes through here.
    pub fn go(&mut self, page: Page) {
        self.leave();
        if page != self.page {
            self.history.back.push(self.page);
            self.history.forward.clear();
            self.page = page;
        }
    }

    /// Shows a tab's page, unless this is the end of dragging the window by the tab. macOS does
    /// that dragging itself, and the tab still gets its press.
    pub fn press_tab(&mut self, tab: Tab, tx: &mut Tx) {
        let by_mouse = tx.press_point().is_some();
        let scale = self.placement.map_or(1.0, |placement| placement.scale);
        if !(by_mouse && self.window_drag.is_drag(scale)) {
            self.go(tab.page());
        }
    }

    pub fn back(&mut self) {
        self.leave();
        self.page = self.history.step(self.page, &self.plan, true);
    }

    pub fn forward(&mut self) {
        self.leave();
        self.page = self.history.step(self.page, &self.plan, false);
    }

    /// Finishes whatever was in progress on the current page.
    fn leave(&mut self) {
        self.commit_draft();
        self.menu = None;
        self.focused_grid = None;
        self.confirming_delete = false;
        self.icon_error = None;
        if !self.importing() {
            self.import = Import::None;
        }
    }

    pub fn importing(&self) -> bool {
        matches!(self.import, Import::Running(_))
    }

    /// Asks where the game is, and imports its parts, machines and recipes.
    pub fn pick_game(&mut self, tx: &mut Tx) {
        let mut options = FileDialogOptions::new()
            .message("Choose the folder that Satisfactory is installed in")
            .confirm_label("Import")
            .add_to_recent(false);
        options.directory = self.game.clone();
        tx.open_folder(options, |app: &mut App, answer, _| match answer {
            Ok(Some(folder)) => app.import(folder),
            Ok(None) => {}
            Err(error) => app.import = Import::Failed(error.to_string()),
        });
    }

    /// Starts reading the game in the background. Two at once would add everything twice.
    fn import(&mut self, folder: PathBuf) {
        if self.importing() {
            return;
        }
        self.game = Some(folder.clone());
        let work = move || game::read(&folder);
        self.import = match task::spawn_reply("import game", self.waker.clone(), work) {
            Ok(reply) => Import::Running(reply),
            Err(error) => Import::Failed(error.to_string()),
        };
    }

    /// Brings the plan into line with the game, once it has been read. Returns whether it had.
    fn finish_import(&mut self) -> bool {
        let Import::Running(reply) = &mut self.import else {
            return false;
        };
        let Some(result) = reply.take() else {
            return false;
        };
        let result = result.map_err(|error| format!("The import failed: {error}."));
        self.import = match result.flatten() {
            Ok(import) => {
                let edits = import.catalogue.edits(&self.plan, new_id);
                let changes = self.edit_all(edits);
                let mut message = summary(&changes);
                if let Some(problem) = import.icon_problem {
                    message = format!("{message} {problem}");
                }
                Import::Done(message)
            }
            Err(error) => Import::Failed(error),
        };
        true
    }

    /// Asks for a file to use as the icon of a part or machine.
    pub fn pick_icon(&mut self, record: Record, tx: &mut Tx) {
        self.icon_error = None;
        let options = FileDialogOptions::new()
            .filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]);
        tx.open_file(options, move |app: &mut App, answer, _| {
            let failed = match answer {
                Ok(Some(path)) => app.icons.import(record, path).err().map(|e| e.to_string()),
                Ok(None) => None,
                Err(error) => Some(error.to_string()),
            };
            app.icon_error = failed.map(|reason| (record, reason));
        });
    }

    /// Hears what became of a file picked for an icon. The item may be gone by now.
    fn icon_imported(&mut self, record: Record, result: Result<Png, String>) {
        match (record, result) {
            (Record::Part(id), Ok(png)) => self.edit(Edit::Part(id, PartEdit::Icon(png))),
            (Record::Machine(id), Ok(png)) => self.edit(Edit::Machine(id, MachineEdit::Icon(png))),
            (_, Ok(_)) => {}
            (_, Err(error)) => self.icon_error = Some((record, error)),
        }
    }

    /// Applies the text being typed and stops editing.
    pub fn commit_draft(&mut self) {
        self.apply_draft();
        self.draft = None;
        self.leaving = None;
    }

    /// Applies the text being typed. The field then shows the plan's value and keeps the caret.
    pub fn submit_draft(&mut self) {
        self.apply_draft();
        self.reset_draft();
    }

    /// Goes back to the plan's value, keeping the caret in the field.
    pub fn reset_draft(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.reset(&self.plan);
        }
    }

    /// Does nothing if the text is unchanged or isn't a valid number.
    fn apply_draft(&mut self) {
        if let Some(edit) = self.draft.as_ref().and_then(Draft::change) {
            self.edit(edit);
        }
    }

    /// The text of a field, which becomes the draft if it wasn't already.
    ///
    /// When focus moves to a field further up the page, Rune tells it so before it tells the old
    /// one, which must not become the draft again by hearing it.
    pub fn draft_mut(&mut self, field: FieldId) -> &mut rune::TextEdit {
        let is_for = |draft: &Option<Draft>| draft.as_ref().is_some_and(|d| d.field == field);
        if !is_for(&self.draft) {
            if is_for(&self.leaving) {
                return &mut self.leaving.as_mut().expect("just checked").edit;
            }
            self.apply_draft();
            self.leaving = self.draft.take();
        } else if self.live_draft(field).is_none() {
            self.draft = None;
        }
        let plan = &self.plan;
        &mut self
            .draft
            .get_or_insert_with(|| Draft::new(field, plan))
            .edit
    }

    /// Hears that a field gained or lost focus, after both fields have.
    pub fn focus_moved(&mut self, field: FieldId, focused: bool) {
        self.leaving = None;
        if !focused && self.live_draft(field).is_some() {
            self.commit_draft();
        }
    }

    /// Hears that a field stopped getting keys, perhaps because the user went to another app. The
    /// rest of the page should then be right, but the field keeps its text and caret.
    pub fn focus_lost(&mut self, field: FieldId) {
        if self.live_draft(field).is_some() {
            self.apply_draft();
        }
    }

    /// The draft, if it is for this field and still being edited.
    pub fn live_draft(&self, field: FieldId) -> Option<&Draft> {
        self.draft
            .as_ref()
            .filter(|draft| draft.field == field && draft.is_live())
    }

    /// The state of a dropdown, which closes any other.
    pub fn menu_mut(&mut self, key: &str) -> &mut ComboboxState {
        if self.menu.as_ref().is_some_and(|menu| menu.key != key) {
            self.menu = None;
        }
        &mut self
            .menu
            .get_or_insert_with(|| Menu {
                key: key.to_owned(),
                state: ComboboxState::default(),
            })
            .state
    }

    pub fn is_collapsed(&self, tab: Tab, category: &str) -> bool {
        self.collapsed.contains(&(tab, category.to_owned()))
    }

    pub fn toggle_collapsed(&mut self, tab: Tab, category: String) {
        let group = (tab, category);
        if !self.collapsed.remove(&group) {
            self.collapsed.insert(group);
        }
    }

    /// Where the window was when the app last quit.
    pub fn saved_placement(&self) -> Option<WindowPlacement> {
        let [x, y, width, height, scale, maximized] = self.prefs.get(PLACEMENT)?;
        Some(WindowPlacement {
            position: (x as i32, y as i32),
            content_size: (width as u32, height as u32),
            scale,
            maximized: maximized != 0.0,
            ..WindowPlacement::default()
        })
    }

    /// Keeps what must outlive the app. Everything that quits ends here, but the app may carry on:
    /// Windows asks it to quit before a shutdown that can still be cancelled.
    ///
    /// Settings are only written now, so that dragging the window never touches the disk.
    pub fn finish(&mut self) {
        self.commit_draft();
        self.saver.flush();
        let collapsed: Vec<_> = self
            .collapsed
            .iter()
            .map(|(tab, category)| [tab.title(), category.as_str()])
            .collect();
        // Losing a setting isn't worth interrupting a quit for.
        let _ = self.prefs.set(COLLAPSED, &collapsed);
        if let Some(game) = self.game.as_ref().and_then(|path| path.to_str()) {
            let _ = self.prefs.set(GAME, &game.to_owned());
        }
        if let Some(placement) = self.placement {
            let (position, size) = placement
                .restore
                .unwrap_or((placement.position, placement.content_size));
            let saved = [
                f64::from(position.0),
                f64::from(position.1),
                f64::from(size.0),
                f64::from(size.1),
                placement.scale,
                f64::from(u8::from(placement.maximized)),
            ];
            let _ = self.prefs.set(PLACEMENT, &saved);
        }
    }

    pub fn title(&self) -> String {
        if self.load_failure.is_some() {
            return NAME.into();
        }
        let tab = self.page.tab().title();
        match self.page.selection(&self.plan) {
            Some(name) => format!("{NAME} - {tab} - {name}"),
            None => format!("{NAME} - {tab}"),
        }
    }
}

/// What the window calls.
impl App {
    pub fn setup(&mut self, waker: Waker) {
        self.icons.start(waker.clone(), &self.plan);
        self.waker = Some(waker);
    }

    /// Runs after every event.
    pub fn poll(&mut self, _now: f64, tx: &mut Tx) -> bool {
        let title = self.title();
        if title != self.title {
            tx.set_title(&title);
            self.title = title;
        }
        let imported = self.icons.imported();
        // Nothing on screen depends on the title.
        let changed = self.finish_import() | !imported.is_empty();
        for (record, result) in imported {
            self.icon_imported(record, result);
        }
        changed
    }

    /// Keys that work wherever focus is: back, forward, and Tab in a dropdown.
    pub fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        // Otherwise Tab would move focus behind an open dropdown, which nothing could then close.
        if event.key == Key::Tab
            && let Some(menu) = &mut self.menu
            && menu.state.is_open()
        {
            menu.state.close();
            tx.focus(format!("{}-box", menu.key), true);
            return true;
        }
        let mods = event.mods;
        let (back, forward) = if tx.key_platform().mac() {
            let plain = !mods.shift && !mods.alt && !mods.ctrl;
            (
                plain && event.is_command('['),
                plain && event.is_command(']'),
            )
        } else {
            let alt = mods.alt && !mods.shift && !mods.ctrl && !mods.logo;
            (
                alt && event.key == Key::Left,
                alt && event.key == Key::Right,
            )
        };
        if back {
            self.back();
        } else if forward {
            self.forward();
        }
        back || forward
    }

    pub fn on_button(&mut self, button: PointerButton, _tx: &mut Tx) -> bool {
        match button {
            PointerButton::Back => self.back(),
            PointerButton::Forward => self.forward(),
            _ => return false,
        }
        true
    }

    pub fn on_placement(&mut self, placement: WindowPlacement, _tx: &mut Tx) -> bool {
        // The first of these is the only word of where the window opened.
        self.window_drag.moved(placement.position);
        if !placement.minimized && !placement.full_screen {
            self.placement = Some(placement);
        }
        false
    }

    /// Only watches. Unlike `on_placement`, this hears of a move before the button is released.
    pub fn on_window_event(&mut self, event: &WindowEvent, _tx: &mut Tx) -> bool {
        match event {
            WindowEvent::PointerButton {
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => self.window_drag.press(),
            &WindowEvent::Moved { x, y } => self.window_drag.moved((x, y)),
            _ => {}
        }
        false
    }

    pub fn on_quit(&mut self, _tx: &mut Tx) {
        self.finish();
    }
}

/// What an import did, counting a recipe whose items changed as changed itself.
fn summary(changes: &Changes) -> String {
    let (mut parts, mut machines, mut recipes) = (0, 0, BTreeSet::new());
    for record in changes.iter() {
        match record {
            Record::Part(_) => parts += 1,
            Record::Machine(_) => machines += 1,
            Record::Recipe(id) | Record::Item(id, _) => {
                recipes.insert(id);
            }
            _ => {}
        }
    }
    if changes.is_empty() {
        return "Everything in the game was already here.".into();
    }
    let count = |count: usize, thing| match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    };
    format!(
        "Added or updated {}, {} and {}.",
        count(parts, "part"),
        count(machines, "machine"),
        count(recipes.len(), "recipe"),
    )
}

impl History {
    /// The nearest page in one direction that still exists and isn't the one shown, or else the
    /// one shown.
    fn step(&mut self, shown: Page, plan: &Plan, back: bool) -> Page {
        let (from, to) = if back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        while let Some(page) = from.pop() {
            if page != shown && page.exists(plan) {
                to.push(shown);
                return page;
            }
        }
        shown
    }
}

impl Page {
    pub fn tab(self) -> Tab {
        match self {
            Self::Facilities(_) => Tab::Facilities,
            Self::Recipes(_) => Tab::Recipes,
            Self::Parts(_) => Tab::Parts,
            Self::Machines(_) => Tab::Machines,
            Self::Statistics => Tab::Statistics,
        }
    }

    /// Identifies the page's detail pane, and its row in a list.
    pub fn key(self) -> String {
        format!("{self:?}")
    }

    /// The name of the selected item.
    fn selection(self, plan: &Plan) -> Option<&str> {
        match self {
            Self::Facilities(id) => plan.facilities.get(&id?).map(|item| item.name.as_str()),
            Self::Recipes(id) => plan.recipes.get(&id?).map(|item| item.name.as_str()),
            Self::Parts(id) => plan.parts.get(&id?).map(|item| item.name.as_str()),
            Self::Machines(id) => plan.machines.get(&id?).map(|item| item.name.as_str()),
            Self::Statistics => None,
        }
    }

    /// Whether anything selected is still in the plan.
    fn exists(self, plan: &Plan) -> bool {
        self == self.tab().page() || self.selection(plan).is_some()
    }
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Facilities,
        Self::Recipes,
        Self::Parts,
        Self::Machines,
        Self::Statistics,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Facilities => "Facilities",
            Self::Recipes => "Recipes",
            Self::Parts => "Parts",
            Self::Machines => "Machines",
            Self::Statistics => "Statistics",
        }
    }

    /// The tab's page with nothing selected.
    pub fn page(self) -> Page {
        match self {
            Self::Facilities => Page::Facilities(None),
            Self::Recipes => Page::Recipes(None),
            Self::Parts => Page::Parts(None),
            Self::Machines => Page::Machines(None),
            Self::Statistics => Page::Statistics,
        }
    }
}
