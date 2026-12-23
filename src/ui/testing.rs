//! A harness for tests that drive the headless runtime.

use std::path::Path;
use std::time::{Duration, Instant};

use rune::prefs::Prefs;
use rune::{Color, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};

use super::field::FieldId;
use crate::app::{App, Page};
use crate::fixtures::main::plan;
use crate::model::Plan;

pub const WIDE: (f32, f32) = (1180.0, 860.0);
pub const NARROW: (f32, f32) = (430.0, 1040.0);

/// The app on the main fixture, driven as a person would.
pub struct Window(pub Runtime<App>);

impl Window {
    pub fn open(size: (f32, f32), page: Page) -> Self {
        Self::open_plan(plan(), size, page)
    }

    /// The app on some other plan.
    pub fn open_plan(plan: Plan, size: (f32, f32), page: Page) -> Self {
        let mut app = App::new(plan, Prefs::memory());
        app.go(page);
        Self::show(app, size)
    }

    pub fn show(app: App, size: (f32, f32)) -> Self {
        let window = crate::window(None).with_state(app).strict_keys(true);
        let mut window = Self(window.headless_runtime(size, Env::new(true, 1.0)));
        window.settle();
        window
    }

    pub fn app(&self) -> &App {
        &self.0.state
    }

    pub fn settle(&mut self) {
        self.0.frame(1.0 / 60.0);
        self.0.settle_all();
        self.0.frame(1.0 / 60.0);
    }

    pub fn click(&mut self, key: &str) {
        self.0.click(key);
        self.settle();
    }

    pub fn click_field(&mut self, field: FieldId) {
        self.click(&field.key());
    }

    /// Answers the open file or folder dialog, and waits for the choice to be read.
    pub fn choose_file(&mut self, path: Option<&Path>) {
        self.0.resolve_file_dialog(path.map(Into::into)).unwrap();
        self.settle();
        let start = Instant::now();
        while self.app().icons.importing() || self.app().importing() {
            assert!(start.elapsed() < Duration::from_secs(10), "still reading");
            std::thread::sleep(Duration::from_millis(1));
            self.0.frame(1.0 / 60.0);
        }
        self.settle();
    }

    /// Moves the pointer and waits for hover colours to fade in and out.
    pub fn point(&mut self, x: f32, y: f32) {
        self.0.pointer_move(x, y);
        for _ in 0..30 {
            self.0.frame(1.0 / 60.0);
        }
    }

    pub fn press(&mut self, key: Key) {
        self.chord(key, Mods::NONE);
    }

    pub fn chord(&mut self, key: Key, mods: Mods) {
        self.0.key(KeyEvent { key, mods });
        self.settle();
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.0.key(KeyEvent::from(Key::Text(c.into())));
            self.0.frame(1.0 / 60.0);
        }
        self.settle();
    }

    /// Replaces the text of the field that has focus.
    pub fn retype(&mut self, text: &str) {
        self.chord(
            Key::Command('a'),
            Mods {
                cmd: true,
                ..Mods::NONE
            },
        );
        self.type_text(text);
    }

    pub fn place(&self, key: &str) -> Option<(f32, f32)> {
        self.0.find(key)
    }

    pub fn has(&self, key: &str) -> bool {
        self.place(key).is_some()
    }

    pub fn fill(&self, key: &str) -> Color {
        let is = |element: &&ElementInfo| element.key.as_deref() == Some(key);
        let elements = self.0.elements();
        elements.iter().find(is).unwrap().effective_fill.unwrap()
    }

    pub fn focus(&self) -> Option<String> {
        let elements = self.0.elements();
        elements.into_iter().find(|e| e.focused)?.key
    }

    pub fn editing(&self) -> bool {
        self.app()
            .draft
            .as_ref()
            .is_some_and(|draft| draft.is_live())
    }
}

/// A picture of one colour.
pub fn picture(width: u32, height: u32, colour: [u8; 4]) -> Vec<u8> {
    let pixels = colour.repeat((width * height) as usize);
    rune::encode_png_rgba8(width, height, &pixels).unwrap()
}

/// The text inside an element, in reading order.
pub fn texts(window: &Window, key: &str) -> Vec<String> {
    let within = format!("{key}/");
    let elements = window.0.elements().into_iter();
    elements
        .filter(|element| element.path.contains(&within))
        .filter_map(|element| element.text)
        .collect()
}

/// The option for one choice in an open dropdown.
pub fn option(dropdown: &str, choice: impl std::fmt::Debug) -> String {
    format!("{dropdown}-option-{choice:?}")
}
