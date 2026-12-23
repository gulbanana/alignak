pub mod assets;
pub mod field;
pub mod gallery;
pub mod icons;
pub mod layout;
pub mod rows;
pub mod theme;
pub mod widgets;

#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

mod facilities;
mod machines;
mod parts;
mod recipes;
mod statistics;

use std::cell::RefCell;

use rune::El;

use crate::app::App;

/// What a page needs to draw itself. The widgets are methods on this.
pub struct Ui<'a> {
    pub app: &'a App,
    /// Whether to use the layout for a narrow window.
    pub narrow: bool,
    /// Open dropdowns, which are drawn over everything else.
    overlays: RefCell<Vec<El>>,
}
