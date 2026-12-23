// Only in release builds, so that the headless tools can still print.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
#[allow(dead_code)] // Scenes use some fixtures and tests use the rest.
mod fixtures;
mod game;
mod model;
mod store;
mod ui;

use rune::dirs::AppDirs;
use rune::prefs::Prefs;
use rune::{AppSpec, Chrome, ColorScheme, WindowPlacement};

use app::{App, Import, LoadFailure, NAME, Page, Tab};
use fixtures::byproduct::MAKE_PLASTIC;
use fixtures::generator::{COAL_GENERATOR, POWER_PLANT};
use fixtures::half_filled::WORKSHOP;
use fixtures::main::{FRAME_WORKS, IRON_PLATE, MAKE_MODULAR_FRAME, SMELTER};
use fixtures::special_outputs::CONCRETE_WORKS;
use model::edit::{Edit, PartEdit, Record};
use store::Saver;
use ui::assets::Asset;

/// Keeps this app's files apart from others'.
const APP_ID: &str = "alignak";

const ICON: &[u8] = include_bytes!("../packaging/alignak.png");

/// From the window's top and left edges to its buttons, on a Mac.
const BUTTONS_TOP: f32 = (ui::theme::TAB_BAR - Chrome::TRAFFIC_LIGHT) / 2.0;

type Scene = (&'static str, fn(&mut App));

const SCENES: &[Scene] = &[
    ("facilities", |app| {
        app.go(Page::Facilities(Some(FRAME_WORKS)))
    }),
    ("facilities-list", |_| {}),
    ("facilities-generator", |app| {
        app.plan = fixtures::generator::plan();
        app.go(Page::Facilities(Some(POWER_PLANT)))
    }),
    ("facilities-half-filled", |app| {
        app.plan = fixtures::half_filled::plan();
        app.go(Page::Facilities(Some(WORKSHOP)))
    }),
    // More kinds of machine than fit on one line.
    ("facilities-special-outputs", |app| {
        app.plan = fixtures::special_outputs::plan();
        app.go(Page::Facilities(Some(CONCRETE_WORKS)))
    }),
    ("recipes", |app| {
        app.go(Page::Recipes(Some(MAKE_MODULAR_FRAME)))
    }),
    ("recipes-byproducts", |app| {
        app.plan = fixtures::byproduct::plan();
        app.go(Page::Recipes(Some(MAKE_PLASTIC)))
    }),
    // The amplifier's picture stands in for the part's own.
    ("parts", |app| {
        let icon = Asset::Amplifier.png().into();
        app.edit(Edit::Part(IRON_PLATE, PartEdit::Icon(icon)));
        app.go(Page::Parts(Some(IRON_PLATE)))
    }),
    ("machines", |app| app.go(Page::Machines(Some(SMELTER)))),
    ("machines-generator", |app| {
        app.plan = fixtures::generator::plan();
        app.go(Page::Machines(Some(COAL_GENERATOR)))
    }),
    ("icon-error", |app| {
        app.go(Page::Parts(Some(IRON_PLATE)));
        app.confirming_delete = true;
        let reason = "Couldn't use notes.png as an icon: unexpected end of image data.";
        app.icon_error = Some((Record::Part(IRON_PLATE), reason.into()));
    }),
    ("statistics", |app| app.go(Tab::Statistics.page())),
    ("statistics-generators", |app| {
        app.plan = fixtures::generator::plan();
        app.plan.augmenters = 2;
        app.go(Tab::Statistics.page());
    }),
    ("widgets", ui::gallery::scene),
    ("save-error", |app| {
        app.go(Page::Facilities(Some(FRAME_WORKS)));
        app.save_error = Some("the disk is full".into());
    }),
    ("import-empty", |app| {
        app.plan = model::Plan::default();
        app.go(Page::Recipes(None));
    }),
    ("import-done", |app| {
        app.go(Page::Parts(Some(IRON_PLATE)));
        let message = "Added or updated 168 parts, 24 machines and 345 recipes.";
        app.import = Import::Done(message.into());
    }),
    ("import-failed", |app| {
        app.go(Page::Machines(None));
        let reason = "That isn't Satisfactory's folder: it has no CommunityResources/Docs in it.";
        app.import = Import::Failed(reason.into());
    }),
    ("load-failure", |app| {
        app.load_failure = Some(LoadFailure {
            path: "/Users/pioneer/Library/Application Support/alignak/alignak.db".into(),
            reason: "the file was saved by a newer version of Alignak".into(),
        })
    }),
];

/// Everything but the state, so that tests drive the same app that runs.
fn window(placement: Option<WindowPlacement>) -> rune::App<App> {
    let window = rune::App::new(AppSpec {
        min_size: Some((360.0, 480.0)),
        scenes: SCENES,
        setup: Some(App::setup),
        poll: Some(App::poll),
        ..AppSpec::without_init(NAME, (1180.0, 860.0), ui::layout::view)
    })
    // On a Mac the tab bar is the title bar, with the window's buttons centred in its height.
    // Other systems ignore this and keep their own title bar.
    .chrome(Chrome {
        full_size_content: true,
        traffic_lights: Some((BUTTONS_TOP, BUTTONS_TOP)),
        // So that dragging a tab moves the window too.
        drag_regions: false,
    })
    // The app is always dark, so its frame is too.
    .color_scheme(ColorScheme::Dark)
    .on_key_capture(App::on_key)
    .on_placement(App::on_placement)
    .on_window_event(App::on_window_event)
    .on_quit(App::on_quit);
    match placement {
        Some(placement) => window.window_placement(placement),
        None => window,
    }
}

fn main() {
    if rune::is_headless() {
        let app = App::new(fixtures::main::plan(), Prefs::memory());
        window(None).with_state(app).run();
        return;
    }
    // Two copies would each hold a plan in memory and overwrite each other's changes.
    if !rune::single_instance(APP_ID) {
        return;
    }
    // Decoding only fails if the embedded picture is broken, which leaves the usual icon.
    let _ = rune::set_app_icon(ICON);
    let prefs = Prefs::open(APP_ID);
    let Some(dirs) = AppDirs::new(APP_ID) else {
        let reason = "there is no home folder to keep it in".into();
        let app = App::failed(String::new(), reason, prefs);
        window(app.saved_placement()).with_state(app).run();
        return;
    };
    let path = dirs.data().join("alignak.db");
    match store::load(&path) {
        Ok(plan) => {
            let mut app = App::new(plan, prefs);
            // Now, because the UI thread shouldn't wait for the disk later.
            app.game = app.game.filter(|game| game.is_dir()).or_else(game::find);
            let window = window(app.saved_placement());
            let handle = window.handle();
            app.saver = Saver::new(&path, move |result| {
                handle.update(move |app: &mut App, _| app.saved(result));
            });
            window.with_state(app).run();
        }
        Err(error) => {
            let app = App::failed(path.display().to_string(), error.to_string(), prefs);
            window(app.saved_placement()).with_state(app).run();
        }
    }
}
