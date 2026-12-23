// Nothing uses these yet. Phase 3 removes both allowances.
#[allow(dead_code)]
mod fixtures;
#[allow(dead_code)]
mod model;
// Until the app is connected to it.
#[allow(dead_code)]
mod store;
mod ui;

use rune::color::hex;
use rune::{AppSpec, Cx, El, Image, ImageCache, SurfaceFit, Waker, el, row};

/// A placeholder until the shell exists: the page colour and every embedded image.
#[derive(Default)]
struct App {
    cache: Option<ImageCache>,
    icons: Vec<Image>,
}

fn view(app: &App, _: &mut Cx<App>) -> El {
    let page = hex("#101715").expect("a valid colour");
    let mut body = row().w_full().h_full().center().gap(16.0).fill(page);
    for icon in &app.icons {
        body = body.child(
            el().size(64.0, 64.0)
                .pixels_fit(icon.pixels(), SurfaceFit::Fit),
        );
    }
    body
}

fn setup(app: &mut App, waker: Waker) {
    let cache = ImageCache::new(waker);
    app.icons = ui::assets::ALL
        .iter()
        .map(|png| cache.load(png.to_vec()))
        .collect();
    app.cache = Some(cache);
}

fn main() {
    rune::run(AppSpec::<App> {
        scenes: &[("assets", |_| {})],
        setup: Some(setup),
        ..AppSpec::new("Alignak", (1180.0, 860.0), App::default, view)
    });
}
