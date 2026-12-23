//! Rows for each kind of item, in the page lists and wherever else they are shown.

use rune::{El, col, row};

use super::Ui;
use super::theme::{BODY, FIELD, LARGE, theme, words};
use super::widgets::{Glyph, glyph};
use crate::app::Page;
use crate::model::balance::balance;
use crate::model::format::usage;
use crate::model::power::facility_power;
use crate::model::query::{
    Icon, RowIcon, facility_inputs, facility_outputs, recipe_inputs, recipe_machine, recipe_outputs,
};
use crate::model::{FacilityId, MachineId, PartId, RecipeId};

/// Icons in recipe and facility rows.
const SMALL_ICON: f32 = 32.0;
/// Icons in part and machine rows.
const LARGE_ICON: f32 = 64.0;
/// How many inputs show without scrolling.
const INPUTS: usize = 4;

impl Ui<'_> {
    pub fn part_row(&self, id: PartId) -> El {
        let name = &self.app.plan.parts[&id].name;
        self.large_row(Page::Parts(Some(id)), Icon::Part(id), name)
    }

    pub fn machine_row(&self, id: MachineId) -> El {
        let name = &self.app.plan.machines[&id].name;
        self.large_row(Page::Machines(Some(id)), Icon::Machine(id), name)
    }

    fn large_row(&self, page: Page, icon: Icon, name: &str) -> El {
        let content = row()
            .w_full()
            .px(8.0)
            // The row's border is drawn over its bottom edge.
            .pb(2.0)
            .gap(8.0)
            .center_y()
            .child(self.icon(icon, LARGE_ICON))
            .child(words(name, LARGE, theme().text).shrink());
        self.list_row(page, name, content)
    }

    pub fn recipe_row(&self, id: RecipeId) -> El {
        let plan = &self.app.plan;
        let recipe = &plan.recipes[&id];
        let page = Page::Recipes(Some(id));
        let machine = recipe.machine.and_then(|id| plan.machines.get(&id));
        let cost = machine.map_or(String::new(), |machine| usage(machine.megawatts.into()));
        let icons = self.icon_strip(
            &recipe_inputs(plan, recipe),
            &recipe_outputs(plan, recipe),
            page == self.app.page(),
        );
        let machine = self.icon(recipe_machine(recipe), SMALL_ICON);
        let content = two_lines(&recipe.name, &cost, icons, machine);
        self.list_row(page, &recipe.name, content)
    }

    pub fn facility_row(&self, id: FacilityId) -> El {
        let plan = &self.app.plan;
        let facility = &plan.facilities[&id];
        let page = Page::Facilities(Some(id));
        let balance = balance(plan, id);
        let icons = self.icon_strip(
            &facility_inputs(plan, id, &balance),
            &facility_outputs(plan, id, &balance),
            page == self.app.page(),
        );
        let power = usage(facility_power(plan, id));
        let notes = words(&facility.notes, BODY, theme().text_sub).shrink();
        let content = two_lines(&facility.name, &power, icons, notes);
        let row = self.list_row(page, &facility.name, content);
        if balance.missing.is_empty() {
            row
        } else {
            row.fill(theme().secondary)
        }
    }

    /// Recipes related to the item on show, each a link. Nothing if there are none.
    pub fn recipe_links(&self, key: &str, label: &str, recipes: Vec<RecipeId>) -> Option<El> {
        let links = recipes.iter().map(|&id| {
            self.recipe_row(id)
                .border(0.0, theme().primary)
                .hover_fill(theme().raised)
        });
        let links = col().w_full().children(links);
        (!recipes.is_empty()).then(|| self.labelled(key, label, links))
    }

    /// What goes in, an arrow and what comes out. Without inputs there is no arrow either.
    pub fn icon_strip(&self, inputs: &[RowIcon], outputs: &[RowIcon], selected: bool) -> El {
        let theme = theme();
        let icons =
            |icons: &[RowIcon]| row().children(icons.iter().map(|icon| self.row_icon(icon)));
        let strip = row().min_w(0.0).shrink();
        let strip = if inputs.is_empty() {
            strip
        } else {
            let colour = if selected {
                theme.primary
            } else {
                theme.text_sub
            };
            let shown = if inputs.len() > INPUTS {
                row()
                    .key("inputs")
                    .w(INPUTS as f32 * SMALL_ICON)
                    .scroll_x()
                    .scroll_edge_fade(SMALL_ICON / 2.0)
                    .child(icons(inputs))
            } else {
                icons(inputs)
            };
            strip
                .child(shown)
                .child(glyph(Glyph::Arrow, SMALL_ICON, colour))
        };
        strip.child(icons(outputs).shrink().clip_x())
    }
}

/// A name with its cost on the right, above icons with something else on the right.
pub fn two_lines(name: &str, cost: &str, icons: El, corner: El) -> El {
    let theme = theme();
    let line = |height, left: El, right: El| {
        row()
            .w_full()
            .h(height)
            .gap(8.0)
            .center_y()
            .child(left)
            .child(right)
    };
    let corner = row()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(FIELD)
        .justify_end()
        .child(corner);
    col()
        .w_full()
        .px(8.0)
        .py(4.0)
        .child(line(
            24.0,
            words(name, BODY, theme.text).grow(1.0).shrink(),
            words(cost, BODY, theme.text_sub),
        ))
        .child(line(SMALL_ICON, icons, corner))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::new_id;
    use crate::fixtures::generator;
    use crate::fixtures::main::*;
    use crate::model::edit::{Edit, ItemEdit};
    use crate::model::{ItemId, Plan};
    use crate::ui::testing::{WIDE, Window, texts};

    const ON_SMELTER: Page = Page::Machines(Some(SMELTER));

    /// Iron Ingot, made from every part.
    fn many_inputs() -> Plan {
        let mut plan = plan();
        for (part, rate) in [
            (IRON_INGOT, 1.0),
            (IRON_PLATE, 2.0),
            (IRON_ROD, 3.0),
            (SCREWS, 4.5),
        ] {
            let id = ItemId(new_id());
            let edit = |change| Edit::Item(MAKE_IRON_INGOT, id, change);
            for edit in [
                Edit::AddIngredient(MAKE_IRON_INGOT, id),
                edit(ItemEdit::Part(part)),
                edit(ItemEdit::Rate(rate)),
            ] {
                plan.apply(edit).unwrap();
            }
        }
        plan
    }

    /// The left edge and tooltip of every icon in a row that has one.
    fn rates(window: &Window) -> Vec<(f32, String)> {
        let elements = window.0.elements().into_iter();
        let icons = elements.filter(|element| element.rect[2..] == [SMALL_ICON; 2]);
        icons
            .filter_map(|icon| Some((icon.rect[0], icon.accessible_name?)))
            .collect()
    }

    #[test]
    fn icons_show_their_rates() {
        let window = Window::open(WIDE, Page::Machines(Some(ASSEMBLER)));
        let texts: Vec<_> = rates(&window).into_iter().map(|(_, text)| text).collect();
        assert_eq!(
            texts,
            [
                "7.5", "140", "5", "12", "3", "2", "90", "250", "15", "30", "60", "5"
            ]
        );
    }

    #[test]
    fn a_recipe_shows_power_as_a_facility_does() {
        let window = Window::open(WIDE, Page::Recipes(None));
        let row = |id| Page::Recipes(Some(id)).key();
        let shown = texts(&window, &row(MAKE_MODULAR_FRAME));
        assert_eq!(shown, ["Modular Frame", "15.0 MW"]);

        let window = Window::open_plan(generator::plan(), WIDE, Page::Recipes(None));
        let shown = texts(&window, &row(generator::BURN_COAL));
        assert_eq!(shown, ["Coal Power", "+75.0 MW"]);
    }

    #[test]
    fn inputs_past_the_fourth_scroll_sideways() {
        let four = Window::open(WIDE, ON_SMELTER);
        assert!(!four.has("inputs"));

        let mut window = Window::open_plan(many_inputs(), WIDE, ON_SMELTER);
        let (x, y) = window.place("inputs").unwrap();
        let output = |window: &Window| rates(window).last().cloned().unwrap();
        let before = output(&window);
        // Four icons, then the arrow.
        assert_eq!(before, (x + 64.0 + 32.0, "30".into()));
        assert_eq!(window.0.scroll_max_f64("inputs"), Some((32.0, 0.0)));
        window.0.wheel_xy(x, y, -500.0, 0.0);
        window.settle();
        assert_eq!(window.0.scroll_offset_f64("inputs"), Some((32.0, 0.0)));
        assert_eq!(output(&window), before);

        // Pressing the icons still follows the link.
        window.click("inputs");
        assert_eq!(window.app().page(), Page::Recipes(Some(MAKE_IRON_INGOT)));
    }

    #[test]
    fn long_names_and_many_icons_stay_inside_the_row() {
        let mut plan = many_inputs();
        plan.recipes.get_mut(&MAKE_IRON_INGOT).unwrap().name = "Ingot ".repeat(50);
        plan.machines.get_mut(&SMELTER).unwrap().name = "Smelter ".repeat(50);
        let window = Window::open_plan(plan, (360.0, 700.0), ON_SMELTER);
        for element in window.0.elements() {
            let [x, _, width, _] = element.rect;
            let scrolled = element.path.contains("inputs/");
            assert!(scrolled || x + width <= 360.5, "{}", element.path);
        }
    }
}
