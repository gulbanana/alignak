# Port plan

Each phase is sized for one agent. Read `CLAUDE.md` first, then the documents the phase names.

```
0 scaffold ─► 1 model ─┬─► 2 storage ──────────────────────┐
                       └─► 3 shell and widgets ─► 4 parts and machines ─► 5 recipes ─► 6 facilities ─┬─► 8 Windows
                                               └► 7 statistics ─────────────────────────────────────┘
```

Phases 2 and 3 can run side by side, and so can 7 and any of 4 to 6. Whichever of 2 and 3 finishes second connects the saver to `App::edit`, shows its errors, and tests that a value still being typed is saved on quit. Pages 4 to 6 are in order because each reuses the last one's rows and widgets.

## For every phase

- `cargo test` and `cargo clippy --all-targets` pass with no warnings.
- Everything runs on macOS, not only in tests. For UI, open the app and use it as well.
- For UI: render the scenes at 1180 × 860 and 430 × 1040, **look at the images**, and compare them with `docs/behaviour.md` and `docs/reference/`.
- Test behaviour by driving the headless runtime, not only by checking images.
- If you learn something the documents don't say, or find them wrong, fix the document in the same change.
- When you finish, mark the phase below and note anything the next agent needs. Don't start the next phase.
- The user asked for each chunk of work to be its own commit. Whoever coordinates the phases makes them; an agent given one phase leaves its work uncommitted.

## Phases

### 0. Scaffold: done

Read: `rune.md`.

- Dependencies and the Rust version pin from `rune.md`. Keep `Cargo.lock` under version control.
- Copy these from `../akycha/wwwroot` to `assets/`: `Facilities`, `Recipes`, `Parts`, `Machines`, `Statistics`, `Icon_Cross`, `ResIcon_Power`, `ResIcon_Transport`, `FICSIT_Coupon` and `Production_amplifier`, all `.png`. (The favicon is only Blazor's logo.) Embed them in the binary with `include_bytes!`.
- A window with the page background, and one scene.

Done when: the window opens, and `--snap` writes a PNG.

Note: the embedded images are constants in `src/ui/assets.rs`. The `assets` scene in `main.rs` is a placeholder for the shell to replace.

### 1. Model: done

Read: `behaviour.md` (all but the look), `architecture.md` (model).

- Everything in `src/model/`, and `fixtures.rs`.
- The main fixture is the plan drawn in the reference images. Use the names exactly. The first recipe for each part is the one the facilities use, and the second makes it an alternate, so that `<` and `>` appear where the images show them.

| Recipe | Machine | In per minute | Out per minute |
| --- | --- | --- | --- |
| Iron Ore | Miner, 5 MW | | 60 Iron Ore |
| Iron Ingot | Smelter, 4 MW | 30 Iron Ore | 30 Iron Ingot |
| Iron Plate | Constructor, 4 MW | 30 Iron Ingot | 20 Iron Plate |
| Iron Rod | Constructor | 15 Iron Ingot | 15 Iron Rod |
| Screws | Constructor | 10 Iron Rod | 40 Screws |
| Cast Screws | Constructor | 12.5 Iron Ingot | 50 Screws |
| Reinforced Iron Plate | Assembler, 15 MW | 30 Iron Plate, 60 Screws | 5 Reinforced Iron Plate |
| Bolted Iron Plate | Assembler | 90 Iron Plate, 250 Screws | 15 Reinforced Iron Plate |
| Modular Frame | Assembler | 3 Reinforced Iron Plate, 12 Iron Rod | 2 Modular Frame |
| Bolted Frame | Assembler | 7.5 Reinforced Iron Plate, 140 Screws | 5 Modular Frame |

| Facility | Category | Runs | Sends | Expect |
| --- | --- | --- | --- | --- |
| Iron Mine | Raw materials | 3.25 Iron Ore | 195 Iron Ore to Smelter | Balanced, 15.8 MW |
| Smelter | Raw materials | 6.5 Iron Ingot | 90 Iron Ingot to Plate Mill, 105 to Rod Mill | Balanced, 25.6 MW |
| Plate Mill | Basic parts | 3 Iron Plate | 60 Iron Plate to Frame Works | Balanced, 12.0 MW |
| Rod Mill | Basic parts | 7 Iron Rod | 105 Iron Rod to Frame Works | Balanced, 28.0 MW |
| Frame Works | Assembly | 5 Modular Frame, 3 Reinforced Iron Plate, 4.5 Screws | 8 Modular Frame to Depot | 30 Iron Plate missing, 2 Modular Frame excess, 8 Assemblers, 5 Constructors, 137.6 MW |
| Depot | Storage | | | 8 Modular Frame excess, no power |

  Frame Works has the note "grid B4, by the lake". Plurals add an "s".
- Add separate fixtures for a generator, an amplified process, alternates of one recipe, a byproduct, special outputs, and a facility with half-filled rows.

Done when: tests cover every facility in that table, every row of the power table, every rule listed under Edits, the exact `Changes` from every kind of edit, sorting and grouping, icon selection for rows, and balanced fractional rates that must not be reported as missing.

Notes:

- `fixtures::all()` lists every fixture by name. Each is a module with `plan()` and constants for its records, such as `fixtures::main::FRAME_WORKS`. The facility called "Smelter" is `SMELTERY`, because `SMELTER` is the machine. `fixtures::item(recipe, n)` and `fixtures::process(facility, n)` give the IDs of rows.
- `fixtures::every_edit(&plan)` (tests only) is a sequence covering every kind of edit on any fixture. Phase 2 can save and reload after each one.
- `query::Icon` says which icon a row shows, not whether the part has a picture. The UI draws the cross for a part or machine without one.
- `parse_whole::<u32>` rejects negatives, and `parse_whole::<i32>` is for megawatts.
- `main.rs` allows dead code for `model` and `fixtures`. Phase 3 removes that.

### 2. Storage: done

Read: `architecture.md` (storage, edits), `docs/reference/schema.sql`, `docs/reference/storage.rs`.

- Everything in `src/store.rs`, with a copy of `docs/reference/schema.sql` in `src/` as the first migration. Leave the original for the spike.
- Loading at startup, the saver, the single-copy check, and flushing on quit, wired into `main.rs` and `app.rs` as far as those exist.
- The spike handles one table and unwraps every error. Take the approach from it, not the code.

Done when tests cover:

- a round trip of a plan using every column, including icons and empty references
- saving after every kind of edit, then loading and getting the same plan back
- a missing file, a damaged file and a newer version (both refused and left untouched)
- a burst of edits producing one save, and an edit just before quitting being kept
- a failed save being reported, then succeeding on the next try

Notes:

- `main.rs` checks for another copy, loads the plan and creates the saver. Headless runs and tests keep `Saver::none()`. `App::saved` hears the result of each save, on the UI thread.
- Quitting waits for the last save. If that one fails, it is too late for the error bar to show it.

### 3. Shell and widgets: done

Read: `rune.md`, `behaviour.md` (look, controls), `architecture.md` (app state, desktop now), `docs/reference/facilities_mock.rs`, `docs/reference/shared_draft.rs` and both images.

- `app.rs`, `theme.rs`, `layout.rs`, `field.rs`, `widgets.rs`, back and forward, and window placement.
- The save error bar and the message for a plan that won't load, each with a scene.
- A scene showing every widget in every state.
- Take the styling from `facilities_mock.rs`, not its structure: it is hard-coded and draws symbols as text.

Done when: tabs switch and deselect, both layouts work, and tests cover back and forward, the draft (Tab, clicking away, Enter, Escape, bad number, changing selection mid-edit), the dropdown, and the delete prompt.

Notes for the pages:

- `facilities.rs`, `recipes.rs`, `parts.rs`, `machines.rs` and `statistics.rs` in `src/ui/` are placeholders showing names only. Replace their contents. `ui/gallery.rs` uses every widget, so copy from it.
- A page is `view(ui: &Ui, selected: Option<PartId>) -> El`, ending in `ui.list_and_detail(list, detail)`. `ui.list(groups, |id| row)` draws the headers, `Add` and "No items". Wrap each row in `ui.list_row(page, label, content)`, which handles selecting; override its fill for a facility with something missing, and add `.hover_fill(theme().raised)` for recipe links.
- Detail panes are `blocks([..])`, with `explained(grid, derived)` for a computed grid 4 points below another.
- Grids are `ui.grid(key, [Column::share("Input"), Column::fixed("Quantity", 170.0)])`, then `.on_add(..)`, `.removable_row(record, label, cells)` or `.row(cells)`, then `.build()`. `ui.derived_grid` is the computed kind. Cells are `ui.field(FieldId::..)`, `ui.dropdown(..)`, `ui.check_box(..)`, `ui.named(id)`, `value(text)`, or a `row()` of `small_button`s. Every grid keeps a last column of 28 for `+` and `-`. Titles are cut short when they don't fit, so use shorter ones when `ui.narrow`.
- Dropdowns take a key that is unique in the window, the current choice, a closure listing the choices, and a closure turning one into an `Edit`. Anything implementing `Choice` can be offered; `SPECIAL_OUTPUTS` lists those choices.
- Change the plan with `app.edit(..)`, the page with `app.go(..)`, and make IDs with `app::new_id()`.
- Tests use `ui/testing.rs`: `Window::open(WIDE, page)`, then `click`, `click_field`, `retype`, `press` and so on, with strict keys on. Keys come from `FieldId::key()`, `Page::key()`, and `option(dropdown, choice)`. A dropdown's trigger is `{key}-trigger`, and a row's `-` is `{record:?}-remove`.
- Remove the dead-code allowances in `main.rs`, `field.rs` and `theme.rs` as the pages start using what they cover.
- `App::finish` runs from `App::on_quit`, commits the draft and finishes the saver. `rune::App::run` never returns, so nothing can be done after it.

### 4. Parts and Machines: done

Read: `rune.md`, `behaviour.md` (list and detail pages, controls, part, machine).

The two simplest pages, and the first use of the list, rows, collapsing groups and image picking. The recipe lists on these pages need the recipe row, so build it here.

Done when: adding, editing, deleting and collapsing work through the headless runtime on both pages.

Notes for phases 5 and 6:

- `ui/rows.rs` has whole list rows: `ui.recipe_row(id)` is what the Recipes page passes to `ui.list(..)`, as Parts does with `ui.part_row(id)`.
- For a facility row, pass `ui.icon_strip(&facility_inputs(..), &facility_outputs(..), selected)` to `two_lines(name, power, icons, corner)`, with the notes as `corner`, and wrap it in `ui.list_row(..)`. `corner` gets the width the icons leave, so give long notes `.shrink()`. A long run of outputs is clipped, not scrolled.
- `share(content)` gives things in a row equal widths. `ui.beside_delete(record, field)` puts Delete beside a field, and `ui.portrait(record, icon, fields)` is the icon with fields to its right. `layout::alert(key, message)` is a red bar.
- `App::pick_icon` opens the dialog, `Icons::import` reads the file on a background thread, and `App::poll` collects the result.
- In tests, `Window::open_plan(plan, size, page)` opens another fixture, and `window.choose_file(path)` answers the file dialog. The same recipe can be linked twice on a page, so click `recipes/{key}` or `used-in/{key}`.
- The remaining dead-code allowances in `main.rs` and `field.rs` cover fields and queries that phases 5 to 7 use.

### 5. Recipes: done

Read: `rune.md`, `behaviour.md` (list and detail pages, controls, recipe).

Done when: the same holds for recipes, along with product and byproduct roles, promotion, Create Alternate, and arriving from a part or machine.

### 6. Facilities: done

Read: `rune.md`, `behaviour.md` (list and detail pages, controls, facility, calculations), both images.

The page that matters most.

Done when: the main fixture matches both reference images, apart from part icons (the fixture has none, so they are crosses) and symbols drawn as shapes, and tests cover stepping through alternates, dropdown contents that depend on the source, a transfer edited from either end, and the missing and excess grids appearing and disappearing as numbers change.

Notes:

- `ui.facility_row(id)` is in `ui/rows.rs`. `ui.totals(key, amounts)` is the row of machine counts, which wraps.
- Scenes `facilities-generator`, `facilities-half-filled` and `facilities-special-outputs` show the other fixtures.

### 7. Statistics: done

Read: `rune.md`, `behaviour.md` (statistics, calculations).

Done when: tests cover every combination of gains, costs and augmenters, including an empty plan.

### 8. Windows: prepared, not run

Read: `rune.md` (Windows), `architecture.md` (storage).

Done from the Mac: the icon, the hidden console, packaging settings, and a type check. The rest needs a Windows machine:

- `cargo test`, then `cargo run`.
- Text, scaling at 100% and 150%, and moving between screens of different scale.
- Dropdowns, tooltips, the file dialog for icons, and Alt+Left, Alt+Right and the mouse's back and forward buttons.
- Saving, then closing with the window's button straight after typing. `alignak.db` should be in the app's folder under `%APPDATA%`, and the text should be there on the next start.
- Starting a second copy, which should bring the first one's window forward and exit.
- `cargo build --release`: no console, and the icon in Explorer and on the taskbar.
- `rune bundle --format win-zip`.

Then replace the unverified notes under "Windows" in `rune.md` with what was found.

## Later, not part of the port

Importing the game's data, undo, partial amplification, a browser or phone version, and sync. `architecture.md` says what to keep possible.

### A more desktop-native UI

Akycha was a website, and the port deliberately keeps its shape for now. The user may want to redesign this later. What comes from the web rather than from the task:

- Each kind of item is a separate page, so only one thing can be seen at a time. Checking a recipe means leaving the facility.
- Following a link replaces what you were looking at, which is why back and forward exist at all.
- Clicking a tab is the way to deselect.
- Everything sits in a centred column at most 1080 wide, however large the window.

No replacement has been designed. Don't start on one during the port, and don't build extra flexibility for it. Keeping the rules in `model/` and navigation in `App::go` is enough.
