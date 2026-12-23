# Working with Rune

What was learned from reading Rune at `7ee62db4ecedbcb62578929f35c9ead219e7549e` (22 December 2026) and running two spikes against it. Items marked *(tried)* were run on a Mac; the rest comes from its documentation and source.

## Getting oriented

Rune is pre-release and changes many times a day, so don't rely on memory of its API. After the first build, Cargo keeps the full source at the pinned commit in `~/.cargo/git/checkouts/rune-*/7ee62db/`. Look things up there. Paths in this table are relative to it:

| Where | What for |
| --- | --- |
| `docs/api-index.md` | Every method on `El`, `Cx`, `Tx`, `App`. Search here before guessing |
| `docs/kit-api-index.md` | The same for the component library |
| `crates/rune/README.md` | The core model, layout rules, key routing, headless flags |
| `REACT.md`, "React habits that bite" | A short list of silent failures |
| `examples/README.md` | Which example shows what. Start with `hello`, then `react-port` |
| `examples/electron-port` | A larger app: files, dialogs, window placement, tests |
| `examples/kit-gallery` | Every component as a scene to render |

Searching tip: handlers are generic, so search for `El::on_submit`, not `El::on_submit(`.

## Dependencies

This set was built and run as a separate project *(tried)*.

```toml
[dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "7ee62db4ecedbcb62578929f35c9ead219e7549e", features = ["native-file-dialog"] }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "7ee62db4ecedbcb62578929f35c9ead219e7549e", default-features = false }
rusqlite = { version = "0.44", features = ["bundled"] }
uuid = { version = "1.30", features = ["v7"] }

[profile.dev]
debug = "line-tables-only"          # halves the time to rebuild this crate

[profile.dev.package."*"]
debug = false
```

- Every Rune line, including the one under `[build-dependencies]`, needs the same URL and `rev`, or Cargo builds two copies.
- Rune pins Rust 1.99.1 in `rust-toolchain.toml`. Do the same here.
- Don't use `opt-level = 1`: Rune says it is banned on Apple silicon with this compiler. Optimising the dependencies at level 2 made the first build take many minutes, for a few seconds saved in tests.
- A first build of this set took about 40 seconds on the development Mac, not counting downloads *(tried)*. `rusqlite` compiles SQLite from C, which needs Xcode's command line tools here and the Visual Studio C++ build tools on Windows. Rune needs those on Windows too.
- To upgrade: change every rev, read what changed in `CHANGELOG.md`, run the tests, and compare the scene renders. Make it a change of its own.

## The model

```rust
fn view(s: &App, cx: &mut Cx<App>) -> El       // pure; runs again after a handler
.on_press(|s: &mut App, tx: &mut Tx| ..)       // changes state between frames
```

- Components are plain functions that return `El`. All state is in one struct.
- `.key("..")` is an element's identity for focus, scrolling and animation. Build keys from IDs, never indices. Siblings must have different keys: duplicates are renamed with a warning, so run tests with `App::strict_keys(true)`. Elsewhere in the window a key may repeat, but then finding or focusing it needs a longer path, such as `used-in/{key}`.
- `Cx` is for reading (`window_size`, layout). `Tx` is for effects in handlers (`focus`, `set_title`, `open_file`, `instant`).
- `poll` must return `true` only if something visible changed, or the window never rests.
- Don't put hover in state. Use `.hover_fill`, `.hover_border`, `.press_fill` and `.hover_group`.
- **A header that reacts to its grid** *(tried)*: `.hover_group()` on the grid and `.group_fill(colour)` on the header. Hovering then needs no state. Focus does: Rune lights a group only for focus that came from the keyboard, so a clicked field wouldn't count. We keep the focused grid's key in `App`, set by `.on_focus_within_change`. Two gaps to allow for: an open dropdown takes focus out of the grid, and nothing is reported when the focused element is removed.
- `poll` runs again after every handler, before the view, so it is a good place for effects that follow from state, such as the window title *(tried)*.
- Changes animate by default. `.instant_changes()` on the root turns that off for everything inside it *(tried)*.
- `cx.web_focus()` makes every pressable element reachable with Tab and pressed by Return. `cx.focus_ring(..)` sets their ring. `cx.no_focus_rescue()` stops Rune moving focus to a neighbour when the focused element is removed, which could put the caret in an unrelated field *(tried)*.

## The window's frame

On a Mac, `Chrome::DEFAULT` draws the app under a transparent title bar: the traffic lights cover the top left of the view and the title is hidden *(tried)*. We keep that and put the tabs there. `Cx::titlebar_inset` says how far the lights reach, and is 0 in full screen and on Windows, which keeps its own title bar. Keep `drag_regions: false`: macOS then moves the window from anywhere in its title bar's height, tabs included, and clicks still reach them. So does the release after a drag, which `App::press_tab` ignores if the window moved more than a click might: `App::on_window_event` hears `Moved` in order with the mouse, whereas `on_placement` waits until the app is idle. With `true` only `.window_drag()` elements move it, and never by a pressable one such as a tab. Add `--chrome` to a headless render to draw where the lights will be; tests can use `rt.set_titlebar_inset(..)`.

## Layout traps

It looks like flexbox, but the defaults differ.

- **Nothing shrinks by default.** Add `.shrink()`, `.truncate()` or `.min_w(0.0)`.
- **`GridTrack::fr(1.0)` won't go narrower than its content.** When each grid row is its own element, columns stop lining up. Use `GridTrack::new(0.0, 1.0)`, and give cells `.min_w(0.0)` and truncated text *(tried)*.
- **Scrolling needs a bounded height.** Every column above a scroller needs `.min_h(0.0)`, and an ancestor needs a real height.
- `.items_center()` and `.center_y()` both centre on the *cross* axis, so `center_y()` in a `col()` centres horizontally.
- Text is one line unless you add `.wrap()`.
- Borders take no layout space unless you add `.border_layout()`.
- `.scroll()` draws no scroll bar. Add `rune_kit::ScrollBar`'s `.scroll_bar(&kit)`, which wraps the scroller.
- A scroller's position belongs to its key *and its place in the tree*. Keep both the same for it to stay put, or change the key to go back to the top *(tried)*.
- `.truncate()` does nothing useful on a `text_input`: without `.single_line()` it wraps, and with it the text is clipped *(tried)*.

## Components to use

| Need | Use | Notes |
| --- | --- | --- |
| Theme | `Kit::from_palette(PaletteSeed { bg, fg, accent })` | Kit components then match our colours. Take exact values from `ui/theme.rs` |
| Text field | `rune::text_input` with a shared draft | `docs/reference/shared_draft.rs` *(tried)* |
| Dropdown | `rune_kit::Combobox` | Searchable. `.option_leading` for icons, `.trigger` for our own box. It shares one state like the draft *(tried)* |
| Overlays | `rune_kit::root(body, layer)` | Dropdowns push into `layer`. The root view must place it on top |
| Icons | `ImageCache`, `Image::pixels`, `El::pixels_fit` | Create the cache once in `AppSpec::setup`. Decoding happens in the background *(tried)* |
| Tooltip | `El::help` | |
| Pick a file | `Tx::open_file` | Needs the `native-file-dialog` feature. In tests, `rt.resolve_file_dialog(path)` answers it *(tried)* |
| Work in the background | `rune::task::spawn_reply` | Give it the waker from `setup`, and take the reply in `poll` *(tried)* |
| Shrink a picture | `rune::raster_rgba_contain`, then `rune::encode_png_rgba8` | Decodes PNG, JPEG, GIF, WebP and BMP, turns photos upright, averages areas and never enlarges. It blocks, so run it in the background *(tried)* |
| Scroll sideways | `El::scroll_x` with `El::scroll_edge_fade` | |
| Back and forward | `El::on_button` on the root for the mouse (`PointerButton::Back`, `Forward`), `App::on_key_capture` for the keys | |
| One running copy | `rune::single_instance` | Call it first in `main`, except when `rune::is_headless()` |
| Reach the app from another thread | `App::handle()`, then `AppHandle::update` | How the store's writer reports a failed save |
| Settings | `rune::prefs::Prefs` | `Prefs::memory()` when headless. Every `set` rewrites a file at once, so ours are only written on quit. No tuples; arrays and `Vec`s work |

Components that look right but aren't:

- **`MasterDetail`** always stacks the list first, and Akycha needs the detail first. Write our own; `facilities_mock.rs` shows how.
- **`EditableGrid`** is a spreadsheet: arrow keys move between cells and Enter starts editing. Our grids are short stacks of ordinary fields, so use rows and fields. Not tried.
- **`NumberField`** wants its own state per field, which defeats the shared draft. Parse text in `FieldId` instead.

## Text input details

All *(tried)* in the spike:

- **After losing focus, Rune calls `.on_edit` once more**, to clear `TextEdit::focused`. That comes after `.on_focus_change`, so it starts a new draft just after the old one was committed. Ignore a draft that is neither focused nor changed (`Draft::is_live`).
- **Fields hear about a change of focus from the top of the page down.** Moving to a field further up calls its `.on_edit` before the old field's, and `.on_focus_change` comes after both. A shared draft must not be handed back to the old field by that call, or the new one loses focus (`App::leaving`).
- **Two fields on screen can't share one `TextEdit`.** Neither of them can then be focused. That is why `FieldId::TransferRate` says which end of the transfer it is.
- **Rune drops focus if a focused field's `TextEdit` is replaced.** On Enter and Escape, change it in place with `replace_text` so that the caret stays.
- `.on_edit(|s| ..)` gives Rune the `TextEdit` to change. Creating the draft inside it means clicking or tabbing in needs no extra step.
- `.on_focus_change(|s, focused, _| ..)` with `false` covers both Tab and clicking elsewhere, so commit there.
- `.on_submit` is Return. `.on_input_key` sees keys before the field, and returning `true` consumes them, as for Escape.
- A combobox with key `recipe-1` has the trigger `recipe-1-trigger`, which is what tests click, and options `recipe-1-option-{id}`.
- A combobox with its own `.trigger(..)` needs that element to have `.role("combobox")`, `.label(..)` and `.focusable(true)`; the kit only adds the press. Its row metrics and hover colour come from the `Kit`.
- While a combobox is open, the first click anywhere outside only closes it.
- Fields without `.label(..)` log an accessibility warning. Give every field and icon button one.

## Checking work without a window

Debug builds have the headless tools built in:

```sh
cargo run -- --list-scenes
cargo run -- --scene facilities --settle --size 1180x860 --snap target/wide.png
cargo run -- --scene facilities --settle --size 430x1040 --scale 1 --snap target/narrow.png
cargo run -- --scene facilities --tree target/tree.json     # elements, positions, accessibility
```

Scenes are named functions that set up state: `AppSpec { scenes: &[("facilities", |s| ..)], .. }`.

In tests, drive the real runtime:

```rust
let mut rt = Runtime::new(state, view, (1180.0, 860.0), Env::new(true, 1.0));
rt.frame(0.0);
rt.click("facility-3/name");
rt.key(KeyEvent::from(Key::Text("X".into())));
rt.key(KeyEvent::from(Key::Tab));
for _ in 0..30 { rt.frame(1.0 / 60.0); }        // let animations finish
assert_eq!(rt.state.plan.facilities[&id].name, "MillX");
```

`Runtime::new` skips `setup`, `poll` and the hooks on `App`, such as `on_key_capture` and `on_quit`. `App::headless_runtime(size, env)` includes them, so `ui/testing.rs` uses that. `Tx::quit` shows up as `rt.take_shell_request()`, and `rt.request_quit(..)` runs `on_quit`. `rt.elements()` gives each element's colours, focus and accessible name.

To see a hovered or focused state, replay a script: `--script file.json --at 1.5`, with steps such as `{"t": 0.1, "type": "move", "key": "delete"}`, `"tap"`, `"type"` and `{"t": 0.3, "focus_key": "delete"}`.

Send text one character at a time. `rt.find(key)` returns an element's position, or `None` if it isn't on screen.

## Live editing

`rune dev --mode hot` opens the app, **on the real plan**, and patches edits into it as files are saved *(tried on a Mac, headless)*. It needs:

- the `rune` CLI, and the `hot` feature in `Cargo.toml`, which the CLI turns on itself;
- Dioxus CLI (`dx`) at exactly 0.7.10. Ignore its offer to update. The ready-made Mac binary also needs Homebrew's `openssl@3`.

Edits to function bodies in `src/ui/` and `src/main.rs` (except `main` itself) patch the running app in under a second and keep its state. Anything else, such as a changed type or signature or any edit to `src/app.rs` or `src/model/`, rebuilds and relaunches it. Quit any other copy of the app first: only one may run, so the new one would exit at once.

`--mode restart` always relaunches, and needs neither `dx` nor the feature. Rune says `dx` 0.7.10 has patching bugs on Windows, so plain `rune dev` restarts there.

## Windows

The app has never been run on Windows. From a Mac, it type-checks for `x86_64-pc-windows-msvc`, with a stand-in for the C compiler that `rusqlite` needs, and the icon resource is generated.

- The MSVC toolchain and the Visual Studio C++ build tools should be enough.
- `build.rs` embeds the icon, version and manifest from `packaging/`, using a helper from `rune-update`. It does nothing on other systems. `rune::set_app_icon` sets the icon of the window and taskbar, and of the Dock on a Mac.
- Release builds have no console, and debug builds keep it so that the headless tools can print.
- Don't touch files on the UI thread. Rune warns that antivirus filters make this slow.
- `rune bundle`, from Rune's CLI, builds a folder, a zip or an MSIX package. Its settings are under `[package.metadata.rune.bundle]` in `Cargo.toml`.

To repeat the type check, make a script that only creates whatever file its `-Fo`, `-out:` or `-o` argument names, and run:

```sh
rustup target add x86_64-pc-windows-msvc
CC_x86_64_pc_windows_msvc=stub AR_x86_64_pc_windows_msvc=stub \
    cargo check --target x86_64-pc-windows-msvc --target-dir target/windows
```

The icon files come from `packaging/alignak.svg`. The `.ico` has bitmaps from 16 to 128 pixels and a PNG at 256, as Rune advises.
