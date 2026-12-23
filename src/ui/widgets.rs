//! The parts that pages are assembled from.

use std::fmt::Debug;
use std::rc::Rc;

use rune::{
    El, GridTrack, Image, LineCap, Shape, SurfaceFit, Tx, canvas, col, color::Color, el, row,
};
use rune_kit::{Combobox, ComboboxOption, ComboboxState};

use super::Ui;
use super::assets::Asset;
use super::icons::ICON_SIDE;
use super::layout::alert;
use super::theme::{
    BLOCK_GAP, BODY, BUTTON, BUTTON_HEIGHT, CELL_GAP, FIELD, FIELD_ICON, GRID_HEADER, INSET,
    capitals, theme, words,
};
use crate::app::App;
use crate::model::edit::{Edit, Record};
use crate::model::format::quantity;
use crate::model::query::{Icon, RowIcon, recipe_outputs};
use crate::model::{FacilityId, MachineId, PartId, Plan, RecipeId, SpecialOutput};

/// The width of `+` and `-`, and of the column they sit in.
const ROW_BUTTON: f32 = 28.0;
/// The least width of a total, which is that of a grid column of 130.
const TOTAL: f32 = 130.0 + CELL_GAP;
/// The least width of the last total. Two others fit beside it in a window 430 wide.
const LAST_TOTAL: f32 = 116.0;

/// Symbols, drawn as shapes because fonts can't be relied on to have them.
#[derive(Clone, Copy, Debug)]
pub enum Glyph {
    /// From inputs to outputs.
    Arrow,
    Expanded,
    Collapsed,
    Dropdown,
    Plus,
    Minus,
    Previous,
    Next,
}

pub fn glyph(glyph: Glyph, side: f32, colour: Color) -> El {
    let (view, path, stroked) = match glyph {
        Glyph::Arrow => (32.0, "M6 14H20V10L27 16L20 22V18H6Z", false),
        Glyph::Expanded => (14.0, "M1 4H13L7 11Z", false),
        Glyph::Collapsed => (14.0, "M4 1V13L11 7Z", false),
        Glyph::Dropdown => (10.0, "M0 1H10L5 9Z", false),
        Glyph::Plus => (12.0, "M2 6H10M6 2V10", true),
        Glyph::Minus => (12.0, "M2 6H10", true),
        Glyph::Previous => (12.0, "M9 2L3 6L9 10", true),
        Glyph::Next => (12.0, "M3 2L9 6L3 10", true),
    };
    let shape = Shape::new().view_box(view, view);
    canvas(if stroked {
        // As heavy as the capitals on other buttons.
        shape.stroke_svg(path, 2.0, LineCap::Butt, colour)
    } else {
        shape.fill_svg(path, colour)
    })
    .size(side, side)
    .a11y_hidden()
}

/// A large button.
pub fn button(key: &str, label: &str, on_press: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    let theme = theme();
    pressable(key, label, on_press)
        .h(BUTTON_HEIGHT)
        .px(INSET)
        .child(capitals(label, BUTTON, theme.text))
}

/// A large button that can't be used at present.
pub fn disabled_button(key: &str, label: &str) -> El {
    let theme = theme();
    row()
        .key(key)
        .role("button")
        .label(label)
        .disabled(true)
        .h(BUTTON_HEIGHT)
        .px(INSET)
        .center_y()
        .border(1.0, theme.primary)
        .child(capitals(label, BUTTON, theme.raised))
}

/// A small button with a symbol, such as `+`, `-`, `<` and `>`.
pub fn small_button(
    key: &str,
    label: &str,
    symbol: Glyph,
    width: f32,
    on_press: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    pressable(key, label, on_press)
        .size(width, GRID_HEADER)
        .center()
        .child(glyph(symbol, 12.0, theme().text))
}

fn pressable(key: &str, label: &str, on_press: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    let theme = theme();
    row()
        .key(key)
        .role("button")
        .label(label)
        .on_press(on_press)
        .center_y()
        .fill(theme.page)
        .border(1.0, theme.primary)
        .hover_fill(theme.content)
        .press_fill(theme.raised)
}

/// Blocks of a detail pane, one above another.
pub fn blocks(blocks: impl IntoIterator<Item = El>) -> El {
    col().w_full().gap(BLOCK_GAP).children(blocks)
}

/// A grid with the one that is computed from it close beneath.
pub fn explained(grid: El, derived: Option<El>) -> El {
    col().w_full().gap(CELL_GAP).child(grid).children(derived)
}

/// An equal share of the row it is in, however wide its content.
pub fn share(content: El) -> El {
    col().grow(1.0).flex_basis(0.0).min_w(0.0).child(content)
}

/// A read-only value, lined up with the fields of a grid.
pub fn value(text: &str) -> El {
    boxed().child(words(text, BODY, theme().text))
}

/// The inside of anything the height of a field.
fn boxed() -> El {
    row()
        .w_full()
        .min_w(0.0)
        .h(FIELD)
        .px(INSET)
        .gap(8.0)
        .center_y()
}

fn picture(image: Option<&Image>, side: f32) -> El {
    let space = el().size(side, side);
    match image {
        Some(image) => space.pixels_fit(image.pixels(), SurfaceFit::Fit),
        None => space,
    }
}

/// Something a dropdown can offer.
pub trait Choice: Copy + Debug + 'static {
    /// `None` if it is no longer in the plan.
    fn name(self, plan: &Plan) -> Option<&str>;
    fn icon(self, plan: &Plan) -> Option<Icon>;
}

impl Choice for PartId {
    fn name(self, plan: &Plan) -> Option<&str> {
        Some(&plan.parts.get(&self)?.name)
    }

    fn icon(self, _: &Plan) -> Option<Icon> {
        Some(Icon::Part(self))
    }
}

impl Choice for MachineId {
    fn name(self, plan: &Plan) -> Option<&str> {
        Some(&plan.machines.get(&self)?.name)
    }

    fn icon(self, _: &Plan) -> Option<Icon> {
        Some(Icon::Machine(self))
    }
}

impl Choice for RecipeId {
    fn name(self, plan: &Plan) -> Option<&str> {
        Some(&plan.recipes.get(&self)?.name)
    }

    fn icon(self, plan: &Plan) -> Option<Icon> {
        let outputs = recipe_outputs(plan, plan.recipes.get(&self)?);
        outputs.first().map(|output| output.icon)
    }
}

impl Choice for FacilityId {
    fn name(self, plan: &Plan) -> Option<&str> {
        Some(&plan.facilities.get(&self)?.name)
    }

    fn icon(self, _: &Plan) -> Option<Icon> {
        None
    }
}

impl Choice for Option<SpecialOutput> {
    fn name(self, _: &Plan) -> Option<&str> {
        Some(match self {
            None => "None",
            Some(SpecialOutput::Power) => "Power",
            Some(SpecialOutput::Transport) => "Transport",
            Some(SpecialOutput::Coupons) => "Coupons",
        })
    }

    fn icon(self, _: &Plan) -> Option<Icon> {
        self.map(Icon::Special)
    }
}

/// What the special output dropdown offers.
pub const SPECIAL_OUTPUTS: [Option<SpecialOutput>; 4] = [
    None,
    Some(SpecialOutput::Power),
    Some(SpecialOutput::Transport),
    Some(SpecialOutput::Coupons),
];

/// Identifies an option within its dropdown.
fn option_id(choice: impl Choice) -> String {
    format!("{choice:?}")
}

impl Ui<'_> {
    /// An icon for a part, machine or special output.
    pub fn icon(&self, icon: Icon, side: f32) -> El {
        picture(self.app.icons.get(icon), side)
    }

    /// One of the app's own pictures.
    pub fn asset(&self, asset: Asset, side: f32) -> El {
        picture(self.app.icons.asset(asset), side)
    }

    /// An icon in a recipe or facility row, with its rate as a tooltip.
    pub fn row_icon(&self, icon: &RowIcon) -> El {
        let picture = self.icon(icon.icon, 32.0);
        match icon.rate {
            Some(rate) => picture.help(quantity(rate)),
            None => picture,
        }
    }

    /// A read-only name with its icon, lined up with the fields of a grid.
    pub fn named(&self, choice: impl Choice) -> El {
        self.described(boxed(), choice)
    }

    fn described(&self, space: El, choice: impl Choice) -> El {
        let icon = choice.icon(&self.app.plan);
        let name = choice.name(&self.app.plan).unwrap_or_default();
        space
            .children(icon.map(|icon| self.icon(icon, FIELD_ICON)))
            .child(words(name, BODY, theme().text).grow(1.0).shrink())
    }

    /// A searchable dropdown. `key` must be unique in the window. `options` only runs while it is
    /// open, so a page with many dropdowns stays cheap.
    pub fn dropdown<T: Choice>(
        &self,
        key: &str,
        label: &str,
        current: Option<T>,
        options: impl FnOnce() -> Vec<T>,
        edit: impl Fn(T) -> Edit + 'static,
    ) -> El {
        let theme = theme();
        let plan = &self.app.plan;
        let closed = ComboboxState::default();
        let state = match &self.app.menu {
            Some(menu) if menu.key == key => &menu.state,
            _ => &closed,
        };
        let open = state.is_open();

        let choices: Vec<_> = if open { options() } else { Vec::new() }
            .into_iter()
            .map(|choice| (option_id(choice), choice))
            .collect();
        let entries: Vec<_> = choices
            .iter()
            .map(|(id, choice)| ComboboxOption::new(id, choice.name(plan).unwrap_or_default()))
            .collect();
        let icons: Vec<_> = choices
            .iter()
            .map(|(id, choice)| {
                let icon = choice.icon(plan)?;
                Some((id.clone(), self.app.icons.get(icon)?.clone()))
            })
            .collect();
        let choices = Rc::new(choices);

        let current = current.filter(|choice| choice.name(plan).is_some());
        let space = boxed()
            .key(format!("{key}-box"))
            .role("combobox")
            .label(label)
            .focusable(true)
            .fill(theme.content)
            .border(1.0, if open { theme.secondary } else { theme.primary })
            .hover_border(theme.secondary)
            .focus_ring(1.0, -1.0, theme.secondary)
            .focus_ring_always();
        let shown = match current {
            Some(choice) => self
                .described(space, choice)
                .a11y_value(choice.name(plan).unwrap_or_default()),
            None => space.child(el().grow(1.0)),
        }
        .child(glyph(Glyph::Dropdown, 10.0, theme.text_sub));

        let menu_key = key.to_owned();
        Combobox::new(key, state, &entries, move |app: &mut App| {
            app.menu_mut(&menu_key)
        })
        .label(label)
        .current(current.map(option_id).as_deref())
        .trigger(shown)
        .fill()
        .match_trigger_width()
        .menu_min_width(240.0)
        .max_height(8.0 * FIELD)
        .show_check(false)
        .surface_fill(theme.content)
        .option_leading(move |option| {
            let icon = icons.iter().flatten().find(|(id, _)| *id == option.id);
            icon.map(|(_, image)| picture(Some(image), FIELD_ICON))
        })
        .on_choose(move |app: &mut App, id, _| {
            if let Some((_, choice)) = choices.iter().find(|(choice, _)| choice == id) {
                app.edit(edit(*choice));
            }
        })
        .build(&theme.kit, &mut self.overlays.borrow_mut())
        .min_w(0.0)
    }

    pub fn check_box(
        &self,
        key: &str,
        label: &str,
        on: bool,
        edit: impl Fn(bool) -> Edit + 'static,
    ) -> El {
        let theme = theme();
        let square = row()
            .key(key)
            .role("checkbox")
            .label(label)
            .checked(on)
            .on_press(move |app: &mut App, _: &mut Tx| app.edit(edit(!on)))
            .size(22.0, 22.0)
            .center()
            .fill(theme.content)
            .border(1.0, theme.primary)
            .hover_border(theme.secondary)
            .children(on.then(|| el().size(16.0, 16.0).fill(Color::WHITE)));
        row().h(FIELD).px(INSET).center_y().child(square)
    }

    /// `Delete`, which asks before deleting, with anything else that belongs beside it.
    pub fn delete_bar(&self, record: Record, beside: Option<El>) -> El {
        let bar = row().w_full().justify_end().center_y().gap(8.0);
        if !self.app.confirming_delete {
            return bar
                .children(beside)
                .child(button("delete", "Delete", |app, tx| {
                    app.confirming_delete = true;
                    tx.focus("delete-cancel", tx.focus_visible());
                }));
        }
        bar.child(words("Really?", BODY, theme().text))
            .child(button("delete-confirm", "Delete", move |app, _| {
                app.edit(Edit::Delete(record))
            }))
            .child(button("delete-cancel", "Cancel", |app, tx| {
                app.confirming_delete = false;
                tx.focus("delete", tx.focus_visible());
            }))
    }

    /// A field with `Delete` to its right.
    pub fn beside_delete(&self, record: Record, field: El) -> El {
        let delete = self.delete_bar(record, None);
        if self.narrow && self.app.confirming_delete {
            // There isn't room for the question and the field.
            return delete;
        }
        row()
            .w_full()
            .center_y()
            .gap(8.0)
            .child(share(field))
            .child(delete.w_fit())
    }

    /// The icon of a part or machine, which picks another when clicked, with fields beside it.
    pub fn portrait(&self, record: Record, icon: Icon, fields: impl IntoIterator<Item = El>) -> El {
        let theme = theme();
        let button = row()
            .key("icon")
            .role("button")
            .label("Choose an icon")
            .on_press(move |app: &mut App, tx: &mut Tx| app.pick_icon(record, tx))
            .size(ICON_SIDE as f32, ICON_SIDE as f32)
            .center()
            .border(1.0, theme.primary)
            .hover_border(theme.secondary)
            .child(self.icon(icon, ICON_SIDE as f32 - 2.0));
        let fields = col().w_full().gap(CELL_GAP).children(fields);
        let error = self.app.icon_error.as_ref();
        let error = error.filter(|(failed, _)| *failed == record);
        col()
            .w_full()
            .gap(CELL_GAP)
            .child(
                row()
                    .w_full()
                    .gap(CELL_GAP)
                    .child(button)
                    .child(share(fields)),
            )
            .children(error.map(|(_, message)| alert("icon-error", message)))
    }

    /// A grid of fields under a header.
    pub fn grid(&self, key: &str, columns: impl Into<Vec<Column>>) -> Grid<'_> {
        Grid {
            ui: self,
            key: key.to_owned(),
            columns: columns.into(),
            derived: false,
            add: None,
            rows: Vec::new(),
        }
    }

    /// A grid of computed values.
    pub fn derived_grid(&self, key: &str, columns: impl Into<Vec<Column>>) -> Grid<'_> {
        Grid {
            derived: true,
            ..self.grid(key, columns)
        }
    }

    /// A label bar over something, usually a field.
    pub fn labelled(&self, key: &str, label: &str, content: El) -> El {
        let bar = self.header(key, false).child(heading(label, false));
        self.lights_up(key, col()).child(bar).child(content)
    }

    /// Amounts, each under its own title. They wrap when there are too many for one line, and the
    /// last one gets the space that is left over.
    pub fn totals<'t>(&self, key: &str, totals: impl IntoIterator<Item = (&'t str, String)>) -> El {
        let mut cells: Vec<_> = totals
            .into_iter()
            .map(|(title, amount)| {
                let title = self.header(key, false).child(heading(title, false));
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(TOTAL)
                    .gap(CELL_GAP)
                    .child(title)
                    .child(value(&amount))
            })
            .collect();
        // It grows so much more than the others that they keep their width on its line.
        let last = cells.pop().map(|cell| cell.grow(1e6).min_w(LAST_TOTAL));
        self.lights_up(key, row())
            .flex_wrap()
            .gaps(CELL_GAP, 0.0)
            .children(cells)
            .children(last)
    }

    fn header(&self, key: &str, derived: bool) -> El {
        let theme = theme();
        let bar = row()
            .key(format!("{key}-header"))
            .w_full()
            .h(GRID_HEADER)
            .center_y();
        if derived {
            return bar;
        }
        let focused = self.app.focused_grid.as_deref() == Some(key);
        bar.fill(if focused {
            theme.secondary
        } else {
            theme.primary
        })
        .group_fill(theme.secondary)
    }

    /// Makes the header inside `content` change colour while anything in it is hovered or focused.
    ///
    /// Rune does the hovering by itself, but only counts focus that came from the keyboard, so
    /// focus is kept in state.
    fn lights_up(&self, key: &str, content: El) -> El {
        let grid = key.to_owned();
        content
            .key(key)
            .w_full()
            .gap(CELL_GAP)
            .hover_group()
            .on_focus_within_change(move |app: &mut App, focused, _: &mut Tx| {
                // Opening a dropdown moves focus into its popup, which is not in the grid.
                let in_menu = app.menu.as_ref().is_some_and(|menu| menu.state.is_open());
                if focused {
                    app.focused_grid = Some(grid.clone());
                } else if app.focused_grid.as_ref() == Some(&grid) && !in_menu {
                    app.focused_grid = None;
                }
            })
    }
}

/// One column of a grid.
pub struct Column {
    title: String,
    picture: Option<Asset>,
    track: GridTrack,
}

impl Column {
    /// A column that shares whatever width the fixed ones leave.
    pub fn share(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            picture: None,
            // Unlike `fr`, this may be narrower than its content. Each row is a grid of its own,
            // so otherwise their columns wouldn't line up.
            track: GridTrack::new(0.0, 1.0),
        }
    }

    pub fn fixed(title: impl Into<String>, width: f32) -> Self {
        Self {
            track: GridTrack::fixed(width),
            ..Self::share(title)
        }
    }

    /// Shows a picture in the header instead of the title.
    pub fn picture(self, picture: Asset) -> Self {
        Self {
            picture: Some(picture),
            ..self
        }
    }
}

fn heading(title: &str, derived: bool) -> El {
    let theme = theme();
    let colour = if derived { theme.primary } else { theme.page };
    words(title, BODY, colour).pl(INSET)
}

/// Every grid keeps a last column for `+` and `-`, so that grids without them still line up.
pub struct Grid<'a> {
    ui: &'a Ui<'a>,
    key: String,
    columns: Vec<Column>,
    derived: bool,
    add: Option<El>,
    rows: Vec<El>,
}

impl Grid<'_> {
    /// Puts `+` in the header.
    pub fn on_add(mut self, label: &str, add: impl Fn(&mut App) + 'static) -> Self {
        let key = format!("{}-add", self.key);
        let button = small_button(&key, label, Glyph::Plus, ROW_BUTTON, move |app, _| add(app));
        self.add = Some(button.group_border(theme().secondary));
        self
    }

    /// A row that can't be removed.
    pub fn row(mut self, cells: impl IntoIterator<Item = El>) -> Self {
        let row = self.line().children(cells);
        self.rows.push(row);
        self
    }

    /// A row with `-`, which deletes `record`.
    pub fn removable_row(
        mut self,
        record: Record,
        remove: &str,
        cells: impl IntoIterator<Item = El>,
    ) -> Self {
        let key = format!("{record:?}");
        let add = format!("{}-add", self.key);
        let button = small_button(
            &format!("{key}-remove"),
            remove,
            Glyph::Minus,
            ROW_BUTTON,
            move |app, tx| {
                app.edit(Edit::Delete(record));
                // The button had focus, and Rune doesn't report losing it by being removed.
                if tx.focus_visible() {
                    tx.focus(&add, true);
                } else {
                    app.focused_grid = None;
                }
            },
        );
        let row = self.line().key(key).children(cells).child(button);
        self.rows.push(row);
        self
    }

    pub fn build(mut self) -> El {
        let titles = self.columns.iter().map(|column| match column.picture {
            Some(asset) => row()
                .px(INSET)
                .label(&column.title)
                .child(self.ui.asset(asset, GRID_HEADER)),
            None => heading(&column.title, self.derived),
        });
        let header = self
            .grid_of(self.ui.header(&self.key, self.derived))
            .children(titles)
            .children(self.add.take());
        self.ui
            .lights_up(&self.key, col())
            .child(header)
            .children(self.rows)
    }

    fn line(&self) -> El {
        self.grid_of(el().w_full())
    }

    fn grid_of(&self, space: El) -> El {
        let tracks: Vec<_> = self
            .columns
            .iter()
            .map(|column| column.track)
            .chain([GridTrack::fixed(ROW_BUTTON)])
            .collect();
        space.items_center().gap(CELL_GAP).grid_columns(&tracks)
    }
}
