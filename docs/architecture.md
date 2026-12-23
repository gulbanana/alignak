# Architecture

One binary crate. State lives in one struct, the view is a function of it, and the plan changes in exactly one way.

```
 key, click ──► handler ──► Plan::apply(Edit) ──► view(&App) redraws
                                   │
                                   └──► Changes ──► writer thread ──► SQLite, after 500 ms of quiet
```

The names below match the code. Update this file when they change.

## Modules

```
src/
  main.rs           window setup, scenes, wiring
  app.rs            App (all state), navigation, page selection, new IDs
  store.rs          SQLite: schema, load, save, the writer thread. No Rune
  fixtures.rs       sample plans for scenes and tests
  game/             reads an installed copy of the game. No Rune but its PNG encoder
    mod.rs          finding the game, and putting the rest together
    docs.rs         its JSON description of itself, into a Catalogue
    pack.rs         files in its containers
    texture.rs      pixels in a texture
    testing.rs      a tiny handwritten game, for tests
  model/            no Rune, no I/O
    mod.rs          Plan, entities, IDs
    edit.rs         Edit, Changes, Plan::apply
    balance.rs      missing, excess, machine counts
    catalogue.rs    what the game contains, and the edits that bring a plan into line with it
    power.rs        clock speeds, power, statistics
    query.rs        sorting, grouping, alternates, local parts, recipes making or using a part, row icons
    format.rs       power and quantity text, parsing typed numbers
  ui/
    theme.rs        colours, sizes, text styles, the Kit
    layout.rs       shell, tab bar, list-and-detail container, list headers, error bar, load failure
    field.rs        FieldId, Draft, the text field
    widgets.rs      grid, dropdown, buttons, check box, symbols, delete bar
    icons.rs        decoded pictures, the plan's and the app's own, and turning a chosen file into an icon
    assets.rs       the images embedded in the binary
    gallery.rs      a scene showing every widget
    testing.rs      a harness for tests that drive the headless runtime
    rows.rs         list rows for each kind of item
    facilities.rs   one file per page
    recipes.rs
    parts.rs
    machines.rs
    statistics.rs
```

`model/` and `store.rs` stay free of Rune so that they can move into a library shared with a server one day. Don't split the crate before then.

## Model

```rust
pub struct PartId(Uuid);         // a newtype for each kind of thing

pub struct Plan {
    pub parts: BTreeMap<PartId, Part>,
    pub machines: BTreeMap<MachineId, Machine>,
    pub recipes: BTreeMap<RecipeId, Recipe>,        // owns BTreeMap<ItemId, Item>
    pub facilities: BTreeMap<FacilityId, Facility>, // owns BTreeMap<ProcessId, Process>
    pub transfers: BTreeMap<TransferId, Transfer>,  // from, to and part are all Option
    pub augmenters: u32,
}
```

- **Relational in memory.** Things refer to each other by ID and are looked up in the plan, so there is no object graph to load, and no way to forget part of one. The database mirrors this structure, but no screen ever queries it.
- **Items and processes have IDs too.** Row keys and field IDs must survive another row being removed, so never identify a row by its index. They are held in maps, so row order is always ID order, both before and after a reload.
- **Icons are `Option<Arc<[u8]>>`**, holding PNG bytes, so that copying the plan stays cheap.
- **Derived values are plain functions**, such as `balance(&Plan, FacilityId)`. Given a facility that no longer exists, they return nothing rather than panic. Call them from the view. Add caching (`Selector` in Rune) only after measuring a problem.
- **Use `f64`**, and treat anything below 0.0005 per minute as zero, which is what displays as 0 at three decimal places. Put that threshold in one place.
- **Special outputs are an enum**, not Akycha's negative IDs.

### IDs

IDs are UUIDv7. They are unique across devices, so an app can create something and use it at once without asking a server for an ID. They also sort by creation time, which gives rows their order and alternates their sequence.

The model never makes an ID, because that reads the clock. `app.rs` creates them with `Uuid::now_v7()` and passes them in through the edit. Tests and fixtures use fixed ones, such as `Uuid::from_u128(1)`.

### Edits

```rust
pub enum Edit {
    AddPart(PartId), AddMachine(MachineId), AddRecipe(RecipeId), AddFacility(FacilityId),
    AddProcess(FacilityId, ProcessId),
    AddInput(FacilityId, TransferId), AddOutput(FacilityId, TransferId),
    AddIngredient(RecipeId, ItemId), AddProduct(RecipeId, ItemId),
    AddAlternate { of: RecipeId, id: RecipeId, product: ItemId },
    Part(PartId, PartEdit),             // Name, Category, Icon, GameId
    Machine(MachineId, MachineEdit),
    Recipe(RecipeId, RecipeEdit),
    Item(RecipeId, ItemId, ItemEdit),
    Facility(FacilityId, FacilityEdit),
    Process(FacilityId, ProcessId, ProcessEdit),
    Transfer(TransferId, TransferEdit),
    Delete(Record),                     // any record but Augmenters, including rows
    Augmenters(u32),
}

/// One row in the database.
pub enum Record { Part(PartId), Machine(MachineId), .., Item(RecipeId, ItemId), .., Augmenters }

/// Every record the edit added, altered or removed.
pub struct Changes(BTreeSet<Record>);

impl Plan {
    /// Applies the edit, or changes nothing.
    pub fn apply(&mut self, edit: Edit) -> Result<Changes, EditError>;
}
```

`apply` keeps the plan valid, so the rules live here and not in the UI:

- It refuses an ID that is unknown, or already used by an add.
- It refuses numbers that aren't finite, and negative ones except megawatts. This matters beyond tidiness: SQLite stores NaN as null, which breaks the `NOT NULL` columns and would make every later save fail.
- Deleting a part, machine, recipe or facility empties every reference to it.
- A transfer left with neither source nor destination is removed.
- Removing a recipe's product promotes its first byproduct.
- Every record affected by those rules is in the returned `Changes`. Deleting a part, for example, also reports each item and transfer that used it. Missing one means the database disagrees with the screen, so test this for every edit.

Edits set values and never adjust them ("machines is 5", not "add 1"), so applying one twice does no harm. Setting a value to what it already was returns empty `Changes`, so there is nothing to save. References can be set but not cleared, as in the UI; only deleting something empties them. Undo isn't in the port, because Akycha has none, but this shape makes it easy to add.

## App state

```rust
struct App {
    plan: Plan,
    page: Page,                              // Facilities(Option<FacilityId>), Recipes(..), .., Statistics
    history: History,                        // pages visited, for back and forward
    draft: Option<Draft>,                    // the text field being edited
    menu: Option<Menu>,                      // the open dropdown: its key and ComboboxState
    focused_grid: Option<String>,            // whose header shows that it has focus
    confirming_delete: bool,
    icon_error: Option<(Record, String)>,    // why a chosen file didn't become an icon
    import: Import,                          // how an import from the game is going, or went
    game: Option<PathBuf>,                   // where the game is. Kept in Prefs
    collapsed: BTreeSet<(Tab, String)>,      // kept in Rune's Prefs, not the plan
    icons: Icons,
    saver: Saver,                            // Saver::none() in headless runs and tests
    save_error: Option<String>,
    load_failure: Option<LoadFailure>,       // shown instead of the app
    ..                                       // prefs, window placement, title
}
```

The selection is part of the page, so going somewhere is one assignment, and going back is another. A tab goes to its page with `None`.

Every edit goes through one method, `App::edit_all(edits)`, or `App::edit(Edit)` for a single one, which applies them, hands the changes to the saver, and deselects anything it deleted. Every change of page goes through `App::go(Page)`, which first commits the draft, then closes the menu and resets the delete prompt. Deselecting something deleted replaces the page and adds no history.

`App::finish` is where every quit ends: it commits the draft, flushes the saver and writes the settings. The app must still work afterwards: Windows runs `on_quit` before a shutdown that can be cancelled.

Pages and widgets get a `Ui`, which holds the `App`, whether the layout is narrow, and the open dropdowns. The widgets are methods on it.

Collapsed groups and window placement go in `Prefs` because they belong to this computer. They are written on quit, not as they change. The augmenter count goes in the database because it belongs to the plan.

### Text fields

`FieldId` names every text or number that can be typed, for example `FieldId::ProcessMachines(FacilityId, ProcessId)`. It has two pure functions, both tested without a UI: `shown`, the text it shows for a plan, and `parse`, the `Edit` that some text means, if any.

All fields share one `Draft { field, edit: TextEdit }`. An idle field shows the plan's value. Typing makes it the draft. The one before is kept until focus has finished moving, for the reason given in `rune.md`. Enter or losing focus commits, and Escape discards. Switching to another app applies the text but leaves the field as it was. Text that hasn't changed is never an edit, so tabbing through a rate shown as 33.333 doesn't round it. `docs/reference/shared_draft.rs` is the working version, including dropdowns that share one state in the same way. The spike clears `draft` directly; the real one turns it into an `Edit`. Dropdowns are identified by a key instead, and their choices go straight to `App::edit`.

This is why no page needs a form object that could disagree with the plan.

## Storage

**One SQLite database, through `rusqlite` with its `bundled` feature.** Memory is the truth while the app runs. The database is read once at startup and then only written.

SQLite was chosen over a single JSON file for three reasons. Its transactions make saves safe without hand-written file replacement. Icons can live beside everything else. And the schema and save code are what a future server would need.

`src/schema.sql` is the first schema, `src/schema-2.sql` adds the game IDs, and `src/store.rs` is the code. `docs/reference/` keeps the spike they came from, which demonstrated the behaviour marked *(tried)*.

```rust
pub fn load(path: &Path) -> Result<Plan, LoadError>;  // LoadError displays the reason

impl Saver {
    pub fn new(path: &Path, on_save: impl Fn(Result<(), String>) + Send + 'static) -> Self;
    pub fn none() -> Self;                            // saves nothing
    pub fn save(&self, plan: &Plan, changes: Changes);
    pub fn flush(&self);                              // saves now and waits; dropping does too
}
```

### Location

`alignak.db` in `rune::dirs::AppDirs::new("alignak")`, in `data()`, which `main.rs` passes to the store as a path. Create the folder if needed. Setting `RUNE_DIRS_ROOT` moves it, which is useful for trying things out.

Only one copy of the app may run, because two would each hold a plan in memory and overwrite each other. Call `rune::single_instance("alignak")` at the start of `main`, except in headless runs, and exit if it returns false.

### Saving

- `App::edit` sends the writer thread a copy of the plan and the `Changes`. The thread waits for 500 ms without another edit, then writes everything outstanding in one transaction. Fifty quick edits become one save *(tried)*.
- For each changed record: if it is still in the plan, insert or update its row; if not, delete the row. This needs one pair of statements per table, not one per kind of edit.
- **Use `INSERT .. ON CONFLICT (id) DO UPDATE`, never `INSERT OR REPLACE`.** Replacing deletes the old row first, which cascades and silently deletes a recipe's items or a facility's processes *(tried)*.
- The writer opens the file for each save. A connection kept open would go on writing to a file that had been moved or deleted, and report success.
- Set `PRAGMA foreign_keys = ON` for the connection, and `PRAGMA defer_foreign_keys = ON` inside each transaction so that rows can be written in any order *(tried)*. The keys then act as a check: if an edit forgets to report a change, the save fails loudly.
- On quit, `App::on_quit` first commits the draft, so that a value still being typed isn't lost. It then flushes the saver, which saves at once and carries on, because the app may too.
- If a save fails, even by panicking, keep the changes and try again with the next edit and on quit. A database locked by another program fails after about 5 seconds, so quitting can take that long. The writer reports success and failure through a callback, so it needs to know nothing about Rune.
- While the last save has failed, show a bar under the tabs, on every page: "Couldn't save: {reason}. Your changes will be saved when this is fixed." White on `#B32121`, the red Akycha used for errors. It goes when a save succeeds.

### Loading and versions

- `PRAGMA user_version` holds the schema version. Migrations are a list of SQL scripts, applied in order, each in a transaction. `schema.sql` is the first.
- `PRAGMA application_id` marks the file as Alignak's. Refuse a database without it, one with a newer version than the app knows, and an empty file.
- Before reading, run SQLite's integrity and foreign key checks. Refuse IDs, numbers and names the app would not have written.
- **If the database exists but won't load**, including one that is too new, show a message instead of the app: the reason, the file's path, and a Quit button. Nothing is editable and nothing is written. Never start with an empty plan, because it would look like lost data and then become so. Opening a damaged file does not alter it *(tried)*.
- Rows are read in any order, because the plan's maps sort them by ID, which is creation order.
- IDs are stored as text. It sorts the same way *(tried)* and can be read in any database tool.

Headless runs use the fixture plan and a saver that does nothing. Tests of the store use a temporary folder.

## Desktop now, phones later

**Target desktop only, but treat a narrow window as a supported size from the first page.** Akycha's hand-designed layout is small (one breakpoint, icon-only tabs, detail above list), and a desktop window can be dragged to that shape. Retrofitting it would mean revisiting every page.

In practice:

- One function in `ui/layout.rs` decides wide or narrow from `Cx::window_size()`. Pages receive the answer and don't invent their own breakpoints.
- Every page has a scene, and is checked at 1180 × 860 and at 430 × 1040.
- Don't do phone-only work: larger touch targets, on-screen keyboard handling, safe areas.

To keep a browser or phone version possible:

- Keep `rusqlite`, files, paths and threads inside `store.rs`.
- Draw arrows, chevrons and ticks as vector shapes. The reference mock uses text characters, and Rune's web build has no fallback fonts for them.
- Nothing may depend on hover alone. Rates in icon tooltips are the existing exception.

### The server we expect, but are not building

If the plan is ever shared between devices, a server will hold the canonical copy and everything will go through its API:

```
desktop ─┐
         ├── edits ──► server: Plan::apply ──► database
browser ─┘
```

- Apps never connect to the database directly. A browser can't, and the rules should live in one place.
- Each app loads the whole plan, applies its own edits immediately, and sends them on, so the network never delays the UI. Akycha's slowness came from waiting for the server on every interaction.
- If two devices change the same field, the last edit wins. This is one person's plan.

What we do now to allow for this is already described above: unique IDs, edits as plain data, `Changes`, and a model and store without Rune. **Build nothing more for it:** no server, no API types, no serialisation, no storage trait with a single implementation, no accounts.

## Game data import

`Import`, on the Recipes, Parts and Machines pages, reads an installed copy of the game and brings the plan into line with it.

```
folder ──► game::read ──► Catalogue ──► Catalogue::edits ──► App::edit_all ──► one save
           (background)                 (the plan, new IDs)
```

`game::read` accepts the game's folder or any folder inside it. The dialog starts at the last folder used, or else at `game::find`'s guess, which is made at startup. Finding the game under Steam's or Epic's usual folders on Windows is unverified.

The formats below were worked out from version 1.2.5.3 *(tried: every icon was extracted and looked at)*.

### Names and numbers

`CommunityResources/Docs/en-US.json` is UTF-16 with a byte order mark. The other languages have the same facts, and any JSON file there will do if that one is missing. It has no explicit licence. The copy of `en-AU.json` in `data/` is identical to `en-US.json`, and a test reads it. Because of that, choosing `data/` in the app imports everything but the icons.

| In the plan | From |
| --- | --- |
| Recipes | Every `FGRecipe` made in a machine. Rate = amount × 60 / duration, and fluids are in litres, so divided by 1000. "Alternate: " is dropped from names, and alternates come after everything else so that `<` and `>` start from the standard recipe |
| Extraction | One recipe per miner, pump or extractor and resource, at the rate for a **normal** node |
| Generators | One recipe per fuel: power × 60 / the fuel's energy, plus water and waste. Power is negative |
| Geothermal generator, resource well pressurizer | A recipe without items, so that they can be put in a facility for their power |
| AWESOME Sink | A machine without recipes, because it takes anything |
| Parts | Whatever those recipes use. Categories are ours: Raw Resources, Fluids, Project Parts, Equipment, FICSMAS, and Standard Parts for the rest |

The particle accelerator, converter and quantum encoder use different power for each recipe, and it swings while they run. A machine here has one number, so it gets the middle of the range that the game gives for the machine. For a particular recipe that can be wrong by half or more.

### Icons

The docs give each texture's path. `/Game/X` is `FactoryGame/Content/X.uasset` in the containers in `FactoryGame/Content/Paks`. They are in the `.utoc` and `.ucas` pair. The `.pak` beside them has none of the icons.

- `game/pack.rs` reads the containers: the `.utoc` is an index with paths, and the `.ucas` holds 64 KiB blocks compressed with Oodle. They are not encrypted. An unknown version is refused rather than guessed at.
- `game/texture.rs` finds the pixels in an asset. It recognises the layout around the pixel format's name instead of parsing the properties before it, so it doesn't need the game's `.usmap`. All the icons are BC3 (DXT5) or plain BGRA. The pixels are at the start of the `.ubulk` file, or for a few textures inside the `.uasset`.
- `oozextract` decompresses Oodle without Epic's library. It says it is MIT, but it is a port of [ooz](https://github.com/powzix/ooz), whose source is under the GPL, version 3. **Settle that before giving the app to anyone else.** The icons are Coffee Stain's too: they go in the user's database and never in this repository.

If the containers can't be read, the import goes ahead without icons and says why.

### Importing again

Parts, machines and recipes have a `game_id`, the game's class name, or `machine/part` for the recipes we make up. An import looks for that first, and then for something entered by hand with the same name.

- The user's: names, plurals, categories, and icons once there is one.
- The game's: power, special outputs, and recipes' machines and items. **These are overwritten**, so a customised recipe should be made with Create Alternate, whose copy has no `game_id`.
- Nothing is deleted, except items that a recipe no longer has.

After an update to the game, run `cargo test --release -- --ignored the_installed_game`, which reads the installed copy and fails if any icon is missing. Set `SATISFACTORY` to its folder if it isn't found, and `ALIGNAK_ICONS` to an existing folder to get the pictures.
