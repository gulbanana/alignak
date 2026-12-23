//! The shell around every page, and the list-and-detail layout that most of them share.

use rune::{Color, Cx, El, ScrollSpec, Tx, col, row, text};
use rune_kit::ScrollBar;

use super::Ui;
use super::assets::Asset;
use super::theme::{BODY, HEADING, LARGE, LIST_HEADER, PADDING, TAB_BAR, style, theme, words};
use super::widgets::{Glyph, button, disabled_button, glyph};
use super::{facilities, gallery, machines, parts, recipes, statistics};
use crate::app::{App, Import, LoadFailure, NAME, Page, Tab};
use crate::model::query::Group;

/// The widest the content gets, however large the window. Backgrounds go on to the edges.
const MAX_WIDTH: f32 = 1080.0;
/// Room for every tab with its title. With less, they are only icons.
const TITLED_TABS: f32 = 810.0;
const TAB_ICON: f32 = 32.0;
/// Between a Mac window's buttons and the first tab.
const BUTTONS_GAP: f32 = 8.0;

pub fn view(app: &App, cx: &mut Cx<App>) -> El {
    let theme = theme();
    cx.foreground(theme.text);
    cx.focus_ring(2.0, -2.0, theme.secondary);
    cx.web_focus();
    // Removing a row shouldn't put the caret in some other field.
    cx.no_focus_rescue();

    let (width, height) = cx.window_size();
    let ui = Ui {
        app,
        narrow: width <= 768.0 && height >= width,
        overlays: Default::default(),
    };
    let content = match &app.load_failure {
        Some(failure) => load_failure(failure),
        None => shell(&ui, tab_bar(&ui, width, cx.titlebar_inset())),
    };
    let window = col()
        .key("window")
        .w_full()
        .h_full()
        .fill(theme.page)
        .instant_changes()
        .on_button(App::on_button)
        .child(content);
    rune_kit::root(window, ui.overlays.into_inner())
}

fn shell(ui: &Ui, tabs: El) -> El {
    let page = if ui.app.gallery {
        gallery::view(ui)
    } else {
        match ui.app.page() {
            Page::Facilities(selected) => facilities::view(ui, selected),
            Page::Recipes(selected) => recipes::view(ui, selected),
            Page::Parts(selected) => parts::view(ui, selected),
            Page::Machines(selected) => machines::view(ui, selected),
            Page::Statistics => statistics::view(ui),
        }
    };
    let panel = col()
        .key("panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .fill(theme().content)
        .child(
            col()
                .key("content")
                .w_full()
                .max_w(MAX_WIDTH)
                .grow(1.0)
                .min_h(0.0)
                .padding(PADDING)
                .child(page),
        );
    col()
        .w_full()
        .h_full()
        .child(tabs)
        .children(ui.app.save_error.as_deref().map(save_error))
        .children(import_bar(&ui.app.import))
        .child(panel)
}

/// The tabs, in line with the content unless the window's own buttons are in the way. `buttons` is
/// how far those reach from the left: 0 where they aren't drawn over the app.
fn tab_bar(ui: &Ui, width: f32, buttons: f32) -> El {
    let theme = theme();
    let clear = if buttons > 0.0 {
        buttons + BUTTONS_GAP
    } else {
        0.0
    };
    let left = ((width - MAX_WIDTH) / 2.0).max(clear);
    let room = width - left;
    let titled = !ui.narrow && room >= TITLED_TABS;
    let padding = if titled {
        PADDING
    } else {
        ((room / Tab::ALL.len() as f32 - TAB_ICON) / 2.0).clamp(0.0, PADDING)
    };
    let tabs = Tab::ALL.into_iter().map(|tab| {
        let active = ui.app.page().tab() == tab;
        let picture = match tab {
            Tab::Facilities => Asset::Facilities,
            Tab::Recipes => Asset::Recipes,
            Tab::Parts => Asset::Parts,
            Tab::Machines => Asset::Machines,
            Tab::Statistics => Asset::Statistics,
        };
        let button = row()
            .key(tab.title())
            .role("tab")
            .label(tab.title())
            .checked(active)
            .on_press(move |app: &mut App, tx: &mut Tx| app.press_tab(tab, tx))
            .h_full()
            .px(padding)
            .gap(4.0)
            .center_y()
            .hover_fill(theme.content)
            .press_fill(theme.raised)
            .child(ui.asset(picture, TAB_ICON));
        let button = if active {
            button.fill(theme.content)
        } else {
            button
        };
        if titled {
            button.child(words(tab.title(), LARGE, theme.text))
        } else {
            button
        }
    });
    row()
        .key("tabs")
        .role("tablist")
        .w_full()
        .h(TAB_BAR)
        .pl(left)
        .children(tabs)
}

fn save_error(reason: &str) -> El {
    let message =
        format!("Couldn't save: {reason}. Your changes will be saved when this is fixed.");
    alert("save-error", &message)
}

/// How an import from the game is going, or went.
fn import_bar(import: &Import) -> Option<El> {
    match import {
        Import::None => None,
        Import::Running(_) => Some(notice("importing", "Importing from Satisfactory…")),
        Import::Done(message) => Some(notice("imported", message)),
        Import::Failed(reason) => Some(alert("import-error", reason)),
    }
}

/// A bar saying what went wrong.
pub fn alert(key: &str, message: &str) -> El {
    bar(key, message).role("alert").fill(theme().error)
}

/// A bar saying what happened.
fn notice(key: &str, message: &str) -> El {
    bar(key, message).role("status").fill(theme().secondary)
}

fn bar(key: &str, message: &str) -> El {
    let message = row()
        .w_full()
        .max_w(MAX_WIDTH)
        .px(PADDING)
        .child(paragraph(message).color(Color::WHITE));
    col()
        .key(key)
        .w_full()
        .items_center()
        .py(8.0)
        .child(message)
}

/// Shown instead of the app when there is a plan that can't be read.
fn load_failure(failure: &LoadFailure) -> El {
    let theme = theme();
    let quit = button("quit", "Quit", |_, tx| tx.quit());
    let message = col()
        .key("load-failure")
        .role("alert")
        .w_full()
        .max_w(560.0)
        .padding(24.0)
        .gap(PADDING)
        .fill(theme.content)
        .child(paragraph(&format!("{NAME} couldn't open your plan")).font(style(LARGE)))
        .child(paragraph(&format!("Reason: {}.", failure.reason)))
        .child(paragraph(&failure.path).color(theme.text_sub))
        .child(paragraph(
            "The file has not been changed. Nothing can be edited until it opens.",
        ))
        .child(row().w_full().justify_end().child(quit));
    col()
        .w_full()
        .h_full()
        .center()
        .padding(PADDING)
        .child(message)
}

fn paragraph(content: &str) -> El {
    text(content)
        .font(style(BODY))
        .color(theme().text)
        .wrap()
        .w_full()
        .selectable(true)
}

/// Content that scrolls when it is taller than the space it is given.
pub fn scrolling(key: String, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
        .scroll_bar(&theme().kit)
}

impl Ui<'_> {
    /// A list with the selected item's details beside it, or above it in a narrow window. With
    /// nothing selected the list has all the space.
    pub fn list_and_detail(&self, list: El, detail: Option<El>) -> El {
        let page = self.app.page();
        let list_key = format!("{}-list", page.tab().title());
        // The key changes with the selection, so its details always start from the top.
        if self.narrow {
            let both = col().w_full().gap(PADDING).children(detail).child(list);
            return scrolling(page.key() + "-page", both);
        }
        let pane = |share, content| {
            col()
                .grow(share)
                .flex_basis(0.0)
                .min_w(0.0)
                .h_full()
                .child(content)
        };
        let detail = detail.map(|detail| pane(2.0, scrolling(page.key() + "-detail", detail)));
        row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .gap(PADDING)
            // In the same place whether or not there is a selection, so that it stays scrolled.
            .child(pane(1.0, scrolling(list_key, list)))
            .children(detail)
    }

    /// The current page's list, under a header for each category. The first header has `Add`, and
    /// `Import` for the kinds of item that the game describes.
    pub fn list<T: Copy>(&self, groups: Vec<Group<'_, T>>, item: impl Fn(T) -> El) -> El {
        let tab = self.app.page().tab();
        let list = col().key("list").w_full();
        if groups.is_empty() {
            let title = words("No items", HEADING, theme().page);
            return list.child(self.list_header(row().px(8.0).center_y().child(title), true));
        }
        list.children(groups.iter().enumerate().flat_map(|(index, group)| {
            let collapsed = self.app.is_collapsed(tab, group.category);
            let title = group_title(tab, group.category, collapsed);
            let shown = if collapsed { &[] } else { &group.ids[..] };
            let header = self.list_header(title, index == 0);
            std::iter::once(header).chain(shown.iter().map(|&id| item(id)))
        }))
    }

    fn list_header(&self, title: El, first: bool) -> El {
        let tab = self.app.page().tab();
        let add = first.then(|| button("add", "Add", move |app, _| app.add(tab)).h(LIST_HEADER));
        let imports = first && matches!(tab, Tab::Recipes | Tab::Parts | Tab::Machines);
        let import = imports.then(|| {
            let button = if self.app.importing() {
                disabled_button("import", "Import")
            } else {
                button("import", "Import", |app, tx| app.pick_game(tx))
            };
            button.h(LIST_HEADER)
        });
        row()
            .w_full()
            .h(LIST_HEADER)
            .fill(theme().primary)
            .items_stretch()
            .child(title.grow(1.0).shrink())
            .children(import)
            .children(add)
    }

    /// One row of a list, which goes to `page` when clicked.
    pub fn list_row(&self, page: Page, label: &str, content: El) -> El {
        let theme = theme();
        let selected = page == self.app.page();
        col()
            .key(page.key())
            .role("button")
            .label(label)
            .on_press(move |app: &mut App, _: &mut Tx| app.go(page))
            .w_full()
            .fill(if selected {
                theme.raised
            } else {
                theme.content
            })
            .press_fill(theme.raised)
            .border_sides([0.0, 0.0, 2.0, 0.0], theme.primary)
            .child(content)
    }
}

fn group_title(tab: Tab, category: &str, collapsed: bool) -> El {
    let theme = theme();
    let owned = category.to_owned();
    let chevron = if collapsed {
        Glyph::Collapsed
    } else {
        Glyph::Expanded
    };
    row()
        .key(format!("group-{category}"))
        .role("button")
        .label(category)
        .expanded(!collapsed)
        .on_press(move |app: &mut App, _: &mut Tx| app.toggle_collapsed(tab, owned.clone()))
        .min_w(0.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .child(glyph(chevron, 10.0, theme.page))
        .child(words(category, HEADING, theme.page))
}
