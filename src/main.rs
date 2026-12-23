mod app;
#[allow(dead_code)] // Scenes use one fixture and tests use the rest.
mod fixtures;
#[allow(dead_code)] // The pages of phases 4 to 7 use the rest.
mod model;
// Until the app is connected to it.
#[allow(dead_code)]
mod store;
mod ui;

use rune::AppSpec;
use rune::prefs::Prefs;

use app::{App, LoadFailure, NAME, Page, Tab};
use fixtures::main::{FRAME_WORKS, IRON_PLATE, MAKE_MODULAR_FRAME, SMELTER};
use model::Plan;

/// Keeps this app's files apart from others'.
const APP_ID: &str = "alignak";

type Scene = (&'static str, fn(&mut App));

const SCENES: &[Scene] = &[
    ("facilities", |app| {
        app.go(Page::Facilities(Some(FRAME_WORKS)))
    }),
    ("facilities-list", |_| {}),
    ("recipes", |app| {
        app.go(Page::Recipes(Some(MAKE_MODULAR_FRAME)))
    }),
    ("parts", |app| app.go(Page::Parts(Some(IRON_PLATE)))),
    ("machines", |app| app.go(Page::Machines(Some(SMELTER)))),
    ("statistics", |app| app.go(Tab::Statistics.page())),
    ("widgets", ui::gallery::scene),
    ("save-error", |app| {
        app.go(Page::Facilities(Some(FRAME_WORKS)));
        app.save_error = Some("the disk is full".into());
    }),
    ("load-failure", |app| {
        app.load_failure = Some(LoadFailure {
            path: "/Users/pioneer/Library/Application Support/alignak/alignak.db".into(),
            reason: "It was saved by a newer version of Alignak (schema 3, but this one only \
                     knows schema 1)."
                .into(),
        })
    }),
];

/// Everything but the state, so that tests drive the same app that runs.
fn window(app: App) -> rune::App<App> {
    let placement = app.saved_placement();
    let spec = AppSpec {
        min_size: Some((360.0, 480.0)),
        scenes: SCENES,
        setup: Some(App::setup),
        poll: Some(App::poll),
        ..AppSpec::without_init(NAME, (1180.0, 860.0), ui::layout::view)
    };
    let window = spec
        .with_state(app)
        .on_key_capture(App::on_key)
        .on_placement(App::on_placement)
        .on_quit(App::on_quit);
    match placement {
        Some(placement) => window.window_placement(placement),
        None => window,
    }
}

fn main() {
    let app = if rune::is_headless() {
        App::new(fixtures::main::plan(), Prefs::memory())
    } else {
        App::new(Plan::default(), Prefs::open(APP_ID))
    };
    window(app).run();
}
