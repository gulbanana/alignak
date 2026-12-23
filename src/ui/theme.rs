//! Akycha's colours, sizes and text styles, and the Kit that Rune's components take theirs from.

use std::sync::LazyLock;

use rune::color::hex;
use rune::{Color, El, TextStyle, text};
use rune_kit::{Kit, PaletteSeed, PopoverMetrics, PopupRowMetrics, Radius};

/// Text sizes: the body, list headers, and statistics and large rows. Tabs and buttons have styles
/// of their own, [`TAB_TITLE`] and [`BUTTON`].
pub const BODY: f32 = 16.0;
pub const HEADING: f32 = 20.0;
pub const LARGE: f32 = 24.0;

/// What can be clicked is in semibold capitals, drawn by [`capitals`]. They need some space between
/// them.
pub const TAB_TITLE: TextStyle = TextStyle::new(12.0, 600.0).tracking(0.8);
pub const BUTTON: TextStyle = TextStyle::new(12.0, 600.0).tracking(0.9);

/// Heights.
pub const FIELD: f32 = 32.0;
pub const GRID_HEADER: f32 = 24.0;
/// Large buttons, and the list headers that hold some of them.
pub const BUTTON_HEIGHT: f32 = 30.0;
/// The same as a Mac's title bar, which is as far down as macOS lets a tab drag the window.
pub const TAB_BAR: f32 = 32.0;

/// Between the panel's edge and its contents, and between the list and the detail.
pub const PADDING: f32 = 16.0;
/// Between blocks of a detail pane.
pub const BLOCK_GAP: f32 = 24.0;
/// Between the rows and columns of a grid, and between it and the grid derived from it.
pub const CELL_GAP: f32 = 4.0;
/// From the edge of a field, header or read-only value to its text.
pub const INSET: f32 = 9.0;
/// Icons in fields and dropdowns.
pub const FIELD_ICON: f32 = 24.0;

pub struct Theme {
    pub primary: Color,
    pub secondary: Color,
    pub page: Color,
    pub content: Color,
    pub raised: Color,
    pub text: Color,
    pub text_sub: Color,
    pub good: Color,
    pub bad: Color,
    /// Behind the message about a failed save.
    pub error: Color,
    pub kit: Kit,
}

pub fn theme() -> &'static Theme {
    static THEME: LazyLock<Theme> = LazyLock::new(|| {
        let colour = |code| hex(code).expect("a valid colour");
        let (page, text, primary) = (colour("#101715"), colour("#E6E6E6"), colour("#FA9549"));
        let (secondary, content) = (colour("#5F668C"), colour("#323232"));
        let raised = colour("#5D5D5D");

        let mut kit = Kit::from_palette(PaletteSeed {
            bg: content,
            fg: text,
            accent: primary,
        });
        kit.radius = Radius::square();
        kit.ty.ui_compact = TextStyle::new(BODY, 400.0);
        kit.c.hover = raised;
        kit.metrics.popup_row = Some(PopupRowMetrics {
            height: FIELD,
            ..PopupRowMetrics::kit(&kit)
        });
        kit.metrics.popover = Some(PopoverMetrics {
            max_width: f32::INFINITY,
            border_color: Some(secondary),
            ..PopoverMetrics::kit(&kit)
        });

        Theme {
            primary,
            secondary,
            page,
            content,
            raised,
            text,
            text_sub: colour("#BFBFBF"),
            good: colour("#008000"),
            bad: colour("#FF0000"),
            error: colour("#B32121"),
            kit,
        }
    });
    &THEME
}

pub fn style(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0)
}

/// One line of text, cut short with an ellipsis where it doesn't fit.
pub fn words(content: &str, size: f32, colour: Color) -> El {
    line(content, style(size), colour)
}

/// The title of a tab or button.
pub fn capitals(content: &str, style: TextStyle, colour: Color) -> El {
    line(&content.to_uppercase(), style, colour)
}

fn line(content: &str, style: TextStyle, colour: Color) -> El {
    text(content)
        .font(style)
        .color(colour)
        .truncate()
        .min_w(0.0)
}
