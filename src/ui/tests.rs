//! Drives the real window, without one, through the main fixture.

use rune::prefs::Prefs;
use rune::{Key, KeyPlatform, Mods, PointerButton, Shell};

use super::field::FieldId;
use super::gallery;
use super::testing::{NARROW, WIDE, Window, option};
use super::theme::theme;
use crate::app::{App, Page, Tab};
use crate::fixtures::main::*;
use crate::fixtures::process;
use crate::game::testing::Install;
use crate::model::edit::{Edit, PartEdit, Record};
use crate::model::query::Icon;
use crate::model::{FacilityId, Plan, RecipeId};
use crate::store::{self, Saver};

fn name(window: &Window) -> &str {
    &window.app().plan.facilities[&FRAME_WORKS].name
}

const FRAME_WORKS_PAGE: Page = Page::Facilities(Some(FRAME_WORKS));
const NAME: FieldId = FieldId::FacilityName(FRAME_WORKS);

#[test]
fn tabs_switch_and_deselect() {
    let mut window = Window::open(WIDE, Page::Facilities(None));
    for tab in Tab::ALL {
        window.click(tab.title());
        assert_eq!(window.app().page(), tab.page());
    }
    window.click("Facilities");
    window.click(&FRAME_WORKS_PAGE.key());
    assert_eq!(window.app().page(), FRAME_WORKS_PAGE);
    assert!(window.has(&NAME.key()));
    window.click("Facilities");
    assert_eq!(window.app().page(), Page::Facilities(None));
    assert!(!window.has(&NAME.key()));
}

#[test]
fn dragging_the_window_by_a_tab_does_not_select_it() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    // What `on_placement` and `on_window_event` pass on, which headless runs don't call.
    let drag = |window: &mut Window, positions: &[(i32, i32)]| {
        let state = &mut window.0.state.window_drag;
        state.moved((100, 100));
        state.press();
        positions.iter().for_each(|&position| state.moved(position));
    };
    drag(&mut window, &[(105, 100)]);
    window.click("Parts");
    assert_eq!(window.app().page(), FRAME_WORKS_PAGE);

    // There and back again.
    drag(&mut window, &[(150, 100), (100, 100)]);
    window.click("Parts");
    assert_eq!(window.app().page(), FRAME_WORKS_PAGE);

    // The keyboard doesn't care where the window has been.
    while window.focus().as_deref() != Some("Parts") {
        window.press(Key::Tab);
    }
    window.press(Key::Enter);
    assert_eq!(window.app().page(), Page::Parts(None));

    // A click that isn't quite still, as on a trackpad.
    drag(&mut window, &[(102, 101), (104, 100)]);
    window.click("Recipes");
    assert_eq!(window.app().page(), Page::Recipes(None));

    // The same distance is twice as many pixels on a sharper screen.
    drag(&mut window, &[(108, 100)]);
    assert!(!window.app().window_drag.is_drag(2.0));
    drag(&mut window, &[(109, 100)]);
    assert!(window.app().window_drag.is_drag(2.0));
}

#[test]
fn the_title_follows_the_page_and_the_name() {
    let mut window = Window::open(WIDE, Page::Facilities(None));
    assert_eq!(window.app().title(), "Alignak - Facilities");
    window.click(&FRAME_WORKS_PAGE.key());
    assert_eq!(window.app().title(), "Alignak - Facilities - Frame Works");
    window.click_field(NAME);
    window.retype("Mill");
    window.press(Key::Enter);
    assert_eq!(window.app().title(), "Alignak - Facilities - Mill");
}

#[test]
fn the_detail_is_beside_the_list_or_above_it() {
    let row = FRAME_WORKS_PAGE.key();
    let wide = Window::open(WIDE, FRAME_WORKS_PAGE);
    let (row_x, row_y) = wide.place(&row).unwrap();
    let (field_x, field_y) = wide.place(&NAME.key()).unwrap();
    assert!(field_x > row_x && (field_y - row_y).abs() < 100.0);

    let narrow = Window::open(NARROW, FRAME_WORKS_PAGE);
    assert!(narrow.place(&NAME.key()).unwrap().1 < narrow.place(&row).unwrap().1);

    // Narrow, but not taller than it is wide.
    let short = Window::open((600.0, 500.0), FRAME_WORKS_PAGE);
    assert!(short.place(&NAME.key()).unwrap().0 > short.place(&row).unwrap().0);
}

#[test]
fn the_panel_reaches_the_edges_of_a_very_wide_window() {
    let window = Window::open((2000.0, 860.0), FRAME_WORKS_PAGE);
    let elements = window.0.elements();
    let width = |key: &str| {
        let is = |e: &&rune::ElementInfo| e.key.as_deref() == Some(key);
        elements.iter().find(is).unwrap().rect[2]
    };
    assert_eq!(width("panel"), 2000.0);
    assert_eq!(width("content"), 1080.0);
}

#[test]
fn tabs_fit_beside_the_buttons_of_the_window() {
    // Reaching as far as the buttons of a Mac window, or not drawn over the app.
    for buttons in [73.0, 0.0] {
        for width in [
            360.0, 430.0, 600.0, 800.0, 885.0, 900.0, 1180.0, 1300.0, 2000.0,
        ] {
            let mut window = Window::open((width, 480.0), Page::Facilities(None));
            window.0.set_titlebar_inset(buttons);
            window.settle();
            let elements = window.0.elements();
            let rect = |key: &str| {
                let is = |e: &&rune::ElementInfo| e.key.as_deref() == Some(key);
                elements.iter().find(is).unwrap().rect
            };
            let [first, ..] = rect("Facilities");
            let [last, _, last_width, _] = rect("Statistics");
            assert!(first >= buttons, "{width}: {first}");
            assert!(last + last_width <= width + 0.5, "{width}: {last}");
            if width >= 1300.0 || buttons == 0.0 {
                assert_eq!(first, rect("content")[0], "{width}");
            }
        }
    }
}

#[test]
fn selecting_keeps_the_list_in_place_and_shows_the_detail() {
    let depot = Page::Facilities(Some(DEPOT));
    let name = FieldId::FacilityName(DEPOT).key();

    let mut wide = Window::open((900.0, 300.0), Page::Facilities(None));
    wide.0.wheel(100.0, 200.0, -1000.0);
    wide.settle();
    let scrolled = wide.place(&depot.key());
    wide.click(&depot.key());
    assert_eq!(wide.app().page(), depot);
    assert_eq!(wide.place(&depot.key()).unwrap().1, scrolled.unwrap().1);

    // The detail is above the list, so there the page goes back to the top.
    let mut narrow = Window::open((380.0, 400.0), FRAME_WORKS_PAGE);
    narrow.0.wheel(100.0, 300.0, -1000.0);
    narrow.settle();
    narrow.click(&depot.key());
    let (_, y) = narrow.place(&name).unwrap();
    assert!((40.0..150.0).contains(&y), "{y}");
}

#[test]
fn back_and_forward_skip_what_was_deleted() {
    let mut app = App::new(plan(), Prefs::memory());
    let part = Page::Parts(Some(SCREWS));
    app.go(FRAME_WORKS_PAGE);
    app.go(part);
    app.go(Page::Statistics);

    app.back();
    assert_eq!(app.page(), part);
    app.back();
    assert_eq!(app.page(), FRAME_WORKS_PAGE);
    app.edit(Edit::Delete(Record::Part(SCREWS)));
    app.forward();
    assert_eq!(app.page(), Page::Statistics);
    app.forward();
    assert_eq!(app.page(), Page::Statistics);
    app.back();
    assert_eq!(app.page(), FRAME_WORKS_PAGE);

    // Deleting the page shown leaves nothing to go back to but the start.
    app.edit(Edit::Delete(Record::Facility(FRAME_WORKS)));
    assert_eq!(app.page(), Page::Facilities(None));
    app.back();
    assert_eq!(app.page(), Page::Facilities(None));

    // Going somewhere new forgets the way forward.
    app.go(Page::Machines(None));
    app.back();
    app.go(Page::Recipes(None));
    app.forward();
    assert_eq!(app.page(), Page::Recipes(None));
}

#[test]
fn back_and_forward_by_key_and_mouse() {
    let alt = Mods {
        alt: true,
        ..Mods::NONE
    };
    let command = Mods {
        cmd: true,
        logo: true,
        ..Mods::NONE
    };
    for (platform, mods, back, forward) in [
        (KeyPlatform::Windows, alt, Key::Left, Key::Right),
        (
            KeyPlatform::Mac,
            command,
            Key::Command('['),
            Key::Command(']'),
        ),
    ] {
        let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
        window.0.set_key_platform(platform);
        window.click_field(NAME);
        window.retype("Mill");
        window.chord(back, mods);
        assert_eq!(window.app().page(), Page::Facilities(None));
        // Leaving a page keeps what was being typed.
        assert_eq!(name(&window), "Mill");
        window.chord(forward, mods);
        assert_eq!(window.app().page(), FRAME_WORKS_PAGE);
    }

    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window
        .0
        .window_button_down(600.0, 700.0, PointerButton::Back);
    window.settle();
    assert_eq!(window.app().page(), Page::Facilities(None));
    window
        .0
        .window_button_down(600.0, 700.0, PointerButton::Forward);
    window.settle();
    assert_eq!(window.app().page(), FRAME_WORKS_PAGE);
}

#[test]
fn leaving_a_field_commits_it() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window.click_field(NAME);
    window.retype("One");
    assert_eq!(name(&window), "Frame Works");
    window.press(Key::Tab);
    assert_eq!(name(&window), "One");

    window.click_field(NAME);
    window.retype("Two");
    window.0.click("panel");
    window.settle();
    assert_eq!(name(&window), "Two");
    assert!(!window.editing());
}

/// Rune updates fields from the top down, so moving up tells the new field before the old one.
#[test]
fn focus_moves_between_fields_in_both_directions() {
    let notes = FieldId::FacilityNotes(FRAME_WORKS);
    let category = FieldId::FacilityCategory(FRAME_WORKS);
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    for (field, text) in [(notes, "One"), (NAME, "Two"), (notes, "Three")] {
        window.click_field(field);
        assert_eq!(window.focus(), Some(field.key()));
        window.retype(text);
    }
    let back = Mods {
        shift: true,
        ..Mods::NONE
    };
    window.chord(Key::Tab, back);
    assert_eq!(window.focus(), Some(category.key()));
    window.type_text("Four");
    window.chord(Key::Tab, back);
    assert_eq!(window.focus(), Some(NAME.key()));
    let facility = &window.app().plan.facilities[&FRAME_WORKS];
    assert_eq!(facility.name, "Two");
    assert_eq!(facility.category, "Four");
    assert_eq!(facility.notes, "Three");
}

#[test]
fn enter_commits_and_escape_discards() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window.click_field(NAME);
    window.retype("Mill");
    window.press(Key::Enter);
    assert_eq!(name(&window), "Mill");

    // The field still has focus, so typing carries on.
    window.type_text("er");
    window.press(Key::Escape);
    assert_eq!(name(&window), "Mill");
    window.type_text("s");
    window.press(Key::Tab);
    assert_eq!(name(&window), "Mills");
}

#[test]
fn a_bad_number_is_discarded() {
    let mut window = Window::open(WIDE, Page::Statistics);
    window.click_field(FieldId::Augmenters);
    window.retype("1,200");
    window.press(Key::Enter);
    assert_eq!(window.app().plan.augmenters, 1200);
    window.retype("-3");
    window.press(Key::Enter);
    assert_eq!(window.app().plan.augmenters, 1200);
    assert_eq!(window.app().draft.as_ref().unwrap().edit.text, "1200");
    window.retype("many");
    window.press(Key::Tab);
    assert_eq!(window.app().plan.augmenters, 1200);
    assert!(!window.editing());
}

#[test]
fn selecting_something_else_commits_the_draft() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window.click_field(NAME);
    window.retype("Mill");
    let depot = Page::Facilities(Some(DEPOT));
    window.click(&depot.key());
    assert_eq!(window.app().page(), depot);
    assert_eq!(name(&window), "Mill");
    assert_eq!(window.app().plan.facilities[&DEPOT].name, "Depot");
    assert!(!window.editing());
}

#[test]
fn quitting_commits_the_draft() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window.click_field(NAME);
    window.retype("Mill");
    window.0.request_quit(rune::QuitReason::User);
    assert_eq!(name(&window), "Mill");
}

#[test]
fn quitting_saves_what_is_being_typed() {
    let folder = std::env::temp_dir().join(format!("alignak-quit-{}", std::process::id()));
    let path = folder.join("alignak.db");
    let mut app = App::new(store::load(&path).unwrap(), Prefs::memory());
    app.saver = Saver::new(&path, |result| result.unwrap());
    let mut window = Window::show(app, WIDE);
    window.click("add");
    let Page::Facilities(Some(id)) = window.app().page() else {
        panic!("the new facility is selected");
    };
    window.click_field(FieldId::FacilityName(id));
    window.retype("Mill");
    window.0.request_quit(rune::QuitReason::User);
    let saved = store::load(&path).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(saved.facilities[&id].name, "Mill");
}

/// Windows asks the app to quit before a shutdown, which something else may then refuse.
#[test]
fn edits_after_a_cancelled_shutdown_are_saved() {
    let folder = std::env::temp_dir().join(format!("alignak-cancel-{}", std::process::id()));
    let path = folder.join("alignak.db");
    let mut app = App::new(store::load(&path).unwrap(), Prefs::memory());
    app.saver = Saver::new(&path, |result| result.unwrap());
    let mut window = Window::show(app, WIDE);
    window.click("add");
    // `request_quit` only works once here, but on Windows a refused quit can be followed by another.
    window.0.state.finish();
    window.click(Tab::Parts.title());
    window.click("add");
    window.0.state.finish();
    let saved = store::load(&path).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(saved, window.app().plan);
    assert_eq!((saved.facilities.len(), saved.parts.len()), (1, 1));
}

#[test]
fn switching_to_another_app_applies_the_draft() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window.0.window_focus(true);
    window.click_field(NAME);
    window.retype("Mill");
    window.0.window_focus(false);
    window.settle();
    assert_eq!(name(&window), "Mill");
    // Coming back, typing carries on where it was.
    window.0.window_focus(true);
    window.type_text("X");
    window.press(Key::Tab);
    assert_eq!(name(&window), "MillX");
}

#[test]
fn tab_closes_a_dropdown() {
    for shift in [false, true] {
        let mut window = gallery();
        window.click("gallery-source-trigger");
        let mods = Mods {
            shift,
            ..Mods::NONE
        };
        window.chord(Key::Tab, mods);
        assert!(!window.has(&option("gallery-source", DEPOT)));
        assert_eq!(window.focus().as_deref(), Some("gallery-source-box"));
        window.chord(Key::Tab, mods);
        assert_ne!(window.focus().as_deref(), Some("gallery-source-box"));
    }
}

#[test]
fn removing_a_row_with_the_keyboard_keeps_focus_in_the_grid() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    let run = process(FRAME_WORKS, 0);
    let remove = format!("{:?}-remove", Record::Process(FRAME_WORKS, run));
    window.click_field(FieldId::ProcessShards(FRAME_WORKS, run));
    while window.focus().as_deref() != Some(&*remove) {
        window.press(Key::Tab);
    }
    window.press(Key::Enter);
    assert_eq!(
        window.app().plan.facilities[&FRAME_WORKS].processes.len(),
        2
    );
    assert_eq!(window.focus().as_deref(), Some("process-add"));
}

#[test]
fn a_failed_save_shows_until_one_succeeds() {
    let mut window = Window::open(WIDE, Page::Statistics);
    assert!(!window.has("save-error"));
    window.0.state.saved(Err("the disk is full".into()));
    window.settle();
    assert!(window.has("save-error"));
    window.click(Tab::Parts.title());
    assert!(window.has("save-error"));
    window.0.state.saved(Ok(()));
    window.settle();
    assert!(!window.has("save-error"));
}

#[test]
fn deleting_asks_first() {
    let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
    window.click("delete");
    assert!(window.has("delete-confirm"));
    assert_eq!(window.focus().as_deref(), Some("delete-cancel"));
    window.press(Key::Enter);
    assert!(!window.has("delete-confirm"));
    assert!(window.app().plan.facilities.contains_key(&FRAME_WORKS));

    // Selecting something else resets it.
    window.click("delete");
    window.click(&Page::Facilities(Some(DEPOT)).key());
    assert!(window.has("delete") && !window.has("delete-confirm"));

    window.click("delete");
    window.click("delete-confirm");
    assert!(!window.app().plan.facilities.contains_key(&DEPOT));
    assert_eq!(window.app().page(), Page::Facilities(None));
    assert!(!window.app().confirming_delete);
}

#[test]
fn groups_collapse_and_stay_collapsed() {
    let mut window = Window::open(WIDE, Page::Facilities(None));
    window.click("group-Assembly");
    assert!(!window.has(&FRAME_WORKS_PAGE.key()));
    assert!(window.has(&Page::Facilities(Some(DEPOT)).key()));

    let folder = std::env::temp_dir().join(format!("alignak-prefs-{}", std::process::id()));
    let path = folder.join("prefs.json");
    let mut app = App::new(plan(), Prefs::at(&path));
    app.toggle_collapsed(Tab::Parts, "Screws, etc".into());
    app.finish();
    let app = App::new(plan(), Prefs::at(&path));
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(app.is_collapsed(Tab::Parts, "Screws, etc"));
    assert!(!app.is_collapsed(Tab::Recipes, "Screws, etc"));
}

#[test]
fn an_empty_list_offers_add() {
    let mut window = Window::show(App::new(Plan::default(), Prefs::memory()), WIDE);
    for tab in [Tab::Facilities, Tab::Recipes, Tab::Parts, Tab::Machines] {
        window.click(tab.title());
        window.click("add");
        assert_ne!(window.app().page(), tab.page());
        assert_eq!(window.app().page().tab(), tab);
    }
    let plan = &window.app().plan;
    assert_eq!(plan.facilities.len() + plan.recipes.len(), 2);
    assert_eq!(plan.parts.len() + plan.machines.len(), 2);
}

#[test]
fn an_unreadable_plan_shows_nothing_else() {
    let app = App::failed("plan.db".into(), "it is damaged".into(), Prefs::memory());
    let mut window = Window::show(app, WIDE);
    assert!(!window.has("tabs"));
    window.click("quit");
    assert!(matches!(window.0.take_shell_request(), Some(Shell::Quit)));
}

/// The gallery, which has every widget, with no dropdown open.
fn gallery() -> Window {
    let mut app = App::new(plan(), Prefs::memory());
    gallery::scene(&mut app);
    app.go(FRAME_WORKS_PAGE);
    app.toggle_collapsed(Tab::Facilities, "Raw materials".into());
    Window::show(app, WIDE)
}

fn recipe(window: &Window) -> Option<RecipeId> {
    window.app().plan.facilities[&FRAME_WORKS].processes[&process(FRAME_WORKS, 1)].recipe
}

fn source(window: &Window) -> Option<FacilityId> {
    window.app().plan.transfers[&PLATES_TO_FRAME_WORKS].from
}

#[test]
fn choosing_with_the_mouse() {
    let mut window = gallery();
    assert!(!window.has(&option("gallery-source", DEPOT)));
    window.click("gallery-source-trigger");
    window.click(&option("gallery-source", DEPOT));
    assert_eq!(source(&window), Some(DEPOT));
    assert!(!window.has(&option("gallery-source", DEPOT)));
}

#[test]
fn choosing_with_the_keyboard() {
    let mut window = gallery();
    window.click("gallery-recipe-trigger");
    window.type_text("cast");
    assert!(window.has(&option("gallery-recipe", CAST_SCREWS)));
    assert!(!window.has(&option("gallery-recipe", MAKE_IRON_ROD)));
    window.press(Key::Enter);
    assert_eq!(recipe(&window), Some(CAST_SCREWS));

    // Focus is back on the dropdown, so Return opens it again, and Escape changes nothing.
    window.press(Key::Enter);
    window.press(Key::Down);
    assert!(window.has(&option("gallery-recipe", MAKE_IRON_ROD)));
    window.press(Key::Escape);
    assert!(!window.has(&option("gallery-recipe", MAKE_IRON_ROD)));
    assert_eq!(recipe(&window), Some(CAST_SCREWS));
}

#[test]
fn opening_a_dropdown_closes_the_other() {
    let mut window = gallery();
    let before = recipe(&window);
    window.click("gallery-recipe-trigger");
    window.type_text("cast");
    // Any click outside an open dropdown only closes it.
    window.click("gallery-source-trigger");
    assert!(!window.has(&option("gallery-recipe", CAST_SCREWS)));
    assert!(!window.has(&option("gallery-source", DEPOT)));
    window.click("gallery-source-trigger");
    // It doesn't inherit what was typed into the other.
    window.click(&option("gallery-source", DEPOT));
    assert_eq!(source(&window), Some(DEPOT));
    assert_eq!(recipe(&window), before);
}

#[test]
fn a_grid_header_follows_hover_and_focus() {
    let mut window = gallery();
    let theme = theme();
    let fill = |window: &Window| window.fill("places-header");
    window.point(1.0, 1.0);
    assert_eq!(fill(&window), theme.primary);
    let (x, y) = window.place("gallery-source-box").unwrap();
    window.point(x, y);
    assert_eq!(fill(&window), theme.secondary);

    // Focus from a click counts too, and lasts while the dropdown is open.
    window.click("gallery-source-trigger");
    window.point(1.0, 1.0);
    assert_eq!(fill(&window), theme.secondary);
    window.press(Key::Escape);
    assert_eq!(fill(&window), theme.secondary);
    window.click("panel");
    window.point(1.0, 1.0);
    assert_eq!(fill(&window), theme.primary);
}

#[test]
fn removing_a_row() {
    let mut window = gallery();
    let id = process(FRAME_WORKS, 1);
    window.click(&format!("{:?}-remove", Record::Process(FRAME_WORKS, id)));
    let processes = &window.app().plan.facilities[&FRAME_WORKS].processes;
    assert!(!processes.contains_key(&id));
    // The button that had focus is gone, so its grid no longer has it.
    window.point(1.0, 1.0);
    assert_eq!(window.fill("processes-header"), theme().primary);
}

#[test]
fn a_check_box_toggles() {
    let mut window = gallery();
    window.click("gallery-recipe-amplified");
    let amplified = |window: &Window| {
        window.app().plan.facilities[&FRAME_WORKS].processes[&process(FRAME_WORKS, 1)].amplified
    };
    assert!(amplified(&window));
}

#[test]
fn fields_and_buttons_have_labels() {
    for window in [
        gallery(),
        Window::open(NARROW, FRAME_WORKS_PAGE),
        Window::open(WIDE, Page::Statistics),
    ] {
        for element in window.0.elements() {
            let name = element.accessible_name.as_deref().unwrap_or_default();
            assert!(!element.focusable || !name.is_empty(), "{}", element.path);
        }
    }
}

#[test]
fn a_new_picture_replaces_the_old_one() {
    let mut window = Window::open(WIDE, Page::Parts(Some(SCREWS)));
    let shown = |window: &Window| window.app().icons.get(Icon::Part(SCREWS)).unwrap().id();
    let cross = shown(&window);
    let mut pictures = vec![cross];
    for shade in [10, 200] {
        let png = rune::encode_png_rgba8(1, 1, &[shade, 0, 0, 255]).unwrap();
        let edit = Edit::Part(SCREWS, PartEdit::Icon(png.into()));
        window.0.state.edit(edit);
        assert!(!pictures.contains(&shown(&window)));
        pictures.push(shown(&window));
    }
    window.0.state.edit(Edit::Delete(Record::Part(SCREWS)));
    assert_eq!(shown(&window), cross);
}

#[test]
fn importing_from_the_game() {
    let install = Install::new("window");
    let mut window = Window::open_plan(Plan::default(), WIDE, Page::Facilities(None));
    // The game doesn't know about facilities.
    assert!(window.has("add") && !window.has("import"));
    window.click("Recipes");
    window.click("import");
    window.choose_file(None);
    assert_eq!(window.app().plan, Plan::default());

    window.click("import");
    window.choose_file(Some(&install.0));
    assert!(window.has("imported"));
    let plan = window.app().plan.clone();
    let count = (plan.parts.len(), plan.machines.len(), plan.recipes.len());
    assert_eq!(count, (2, 2, 3));
    let (&ice, part) = plan.parts.last_key_value().unwrap();
    assert_eq!(part.name, "Ice");
    assert!(window.app().icons.get(Icon::Part(ice)).is_some());
    let recipe = Page::Recipes(plan.recipes.keys().next().copied());
    assert!(window.has(&recipe.key()));

    // Another changes nothing, and going elsewhere puts its result away.
    window.click("import");
    window.choose_file(Some(&install.0));
    assert_eq!(window.app().plan, plan);
    assert!(window.has("imported"));
    window.click("Parts");
    assert!(!window.has("imported"));
}

#[test]
fn an_import_from_the_wrong_folder_says_so() {
    let mut window = Window::open(NARROW, Page::Parts(None));
    window.click("import");
    window.choose_file(Some(&std::env::temp_dir()));
    assert!(window.has("import-error"));
    assert_eq!(window.app().plan, plan());
    window.click("Machines");
    assert!(!window.has("import-error"));
}

#[test]
fn an_import_is_saved() {
    let install = Install::new("saved");
    let path = install.0.join("alignak.db");
    let mut app = App::new(store::load(&path).unwrap(), Prefs::memory());
    app.saver = Saver::new(&path, |result| result.unwrap());
    app.go(Page::Parts(None));
    let mut window = Window::show(app, WIDE);
    window.click("import");
    window.choose_file(Some(&install.0));
    window.0.state.finish();
    assert_eq!(store::load(&path).unwrap(), window.app().plan);
    assert_eq!(window.app().plan.parts.len(), 2);
}
