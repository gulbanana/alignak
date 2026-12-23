//! The Recipes page.

use rune::El;

use super::Ui;
use super::field::FieldId;
use super::widgets::{Column, blocks, button, disabled_button};
use crate::app::{Page, new_id};
use crate::model::edit::{Edit, ItemEdit, RecipeEdit, Record};
use crate::model::query::{grouped_recipes, sorted_machines, sorted_parts};
use crate::model::{Item, ItemId, RecipeId, Role};

pub fn view(ui: &Ui, selected: Option<RecipeId>) -> El {
    let list = ui.list(grouped_recipes(&ui.app.plan), |id| ui.recipe_row(id));
    ui.list_and_detail(list, selected.map(|id| detail(ui, id)))
}

fn detail(ui: &Ui, id: RecipeId) -> El {
    let plan = &ui.app.plan;
    let recipe = &plan.recipes[&id];
    let machine = ui.dropdown(
        "machine",
        "Machine",
        recipe.machine,
        || sorted_machines(plan),
        move |machine| Edit::Recipe(id, RecipeEdit::Machine(machine)),
    );
    let made = |item: &Item| item.role != Role::Ingredient;
    let alternate = if recipe.product().is_some() {
        button("alternate", "Create Alternate", move |app, _| {
            let alternate = RecipeId(new_id());
            app.edit(Edit::AddAlternate {
                of: id,
                id: alternate,
                product: ItemId(new_id()),
            });
            app.go(Page::Recipes(Some(alternate)));
        })
    } else {
        disabled_button("alternate", "Create Alternate")
    };
    blocks([
        ui.labelled("name", "Name", ui.field(FieldId::RecipeName(id))),
        ui.labelled("machine-block", "Machine", machine),
        items(
            ui,
            id,
            "Ingredient",
            |item| !made(item),
            Edit::AddIngredient,
        ),
        items(ui, id, "Product", made, Edit::AddProduct),
        ui.delete_bar(Record::Recipe(id), Some(alternate)),
    ])
}

/// A grid of the recipe's items that are `shown`.
fn items(
    ui: &Ui,
    recipe: RecipeId,
    title: &str,
    shown: impl Fn(&Item) -> bool,
    add: fn(RecipeId, ItemId) -> Edit,
) -> El {
    let plan = &ui.app.plan;
    let width = if ui.narrow { 116.0 } else { 170.0 };
    let columns = [Column::share(title), Column::fixed("Quantity", width)];
    let noun = title.to_lowercase();
    let grid = ui
        .grid(&noun, columns)
        .on_add(&format!("Add {noun}"), move |app| {
            app.edit(add(recipe, ItemId(new_id())));
        });
    let items = &plan.recipes[&recipe].items;
    items
        .iter()
        .filter(|(_, item)| shown(item))
        .fold(grid, |grid, (&id, item)| {
            let part = ui.dropdown(
                &part_key(id),
                title,
                item.part,
                || sorted_parts(plan),
                move |part| Edit::Item(recipe, id, ItemEdit::Part(part)),
            );
            let rate = ui.field(FieldId::ItemRate(recipe, id));
            let record = Record::Item(recipe, id);
            grid.removable_row(record, &format!("Remove {noun}"), [part, rate])
        })
        .build()
}

fn part_key(id: ItemId) -> String {
    format!("{id:?}-part")
}

#[cfg(test)]
mod tests {
    use rune::Key;

    use super::*;
    use crate::fixtures::main::*;
    use crate::fixtures::{byproduct, half_filled, item};
    use crate::model::{PartId, Recipe};
    use crate::ui::testing::{NARROW, WIDE, Window, option};
    use crate::ui::theme::theme;

    const FRAME: Page = Page::Recipes(Some(MAKE_MODULAR_FRAME));

    fn selected(window: &Window) -> RecipeId {
        let Page::Recipes(Some(id)) = window.app().page() else {
            panic!("a recipe is selected");
        };
        id
    }

    fn recipe(window: &Window) -> &Recipe {
        &window.app().plan.recipes[&selected(window)]
    }

    fn choose(window: &mut Window, dropdown: &str, choice: impl std::fmt::Debug) {
        window.click(&format!("{dropdown}-trigger"));
        window.click(&option(dropdown, choice));
    }

    /// Part, role and rate of each item.
    fn items(window: &Window) -> Vec<(Option<PartId>, Role, f64)> {
        let items = recipe(window).items.values();
        items
            .map(|item| (item.part, item.role, item.rate))
            .collect()
    }

    #[test]
    fn building_a_recipe() {
        let mut window = Window::open(NARROW, Page::Recipes(None));
        window.click("add");
        let id = selected(&window);
        assert_eq!(*recipe(&window), Recipe::default());
        assert!(window.has("group-Recipes"));

        window.click_field(FieldId::RecipeName(id));
        window.retype("Pressed Plate");
        choose(&mut window, "machine", CONSTRUCTOR);
        assert_eq!(recipe(&window).name, "Pressed Plate");
        assert_eq!(recipe(&window).machine, Some(CONSTRUCTOR));

        for (add, part, rate) in [
            ("ingredient-add", IRON_INGOT, "1,200"),
            ("product-add", IRON_PLATE, "37.5"),
            ("product-add", SCREWS, "2"),
        ] {
            window.click(add);
            let (&item, _) = recipe(&window).items.last_key_value().unwrap();
            choose(&mut window, &part_key(item), part);
            window.click_field(FieldId::ItemRate(id, item));
            window.retype(rate);
            window.press(Key::Enter);
        }
        assert_eq!(
            items(&window),
            [
                (Some(IRON_INGOT), Role::Ingredient, 1200.0),
                (Some(IRON_PLATE), Role::Product, 37.5),
                (Some(SCREWS), Role::Byproduct, 2.0),
            ]
        );
        // It has moved to its product's category.
        assert!(!window.has("group-Recipes"));
        assert!(window.has(&window.app().page().key()));
    }

    #[test]
    fn removing_the_product_promotes_a_byproduct() {
        let id = byproduct::MAKE_PLASTIC;
        let page = Page::Recipes(Some(id));
        let mut window = Window::open_plan(byproduct::plan(), WIDE, page);
        let remove = |n| format!("{:?}-remove", Record::Item(id, item(id, n)));
        window.click(&remove(1));
        let oil = (Some(byproduct::CRUDE_OIL), Role::Ingredient, 30.0);
        let residue = (Some(byproduct::RESIDUE), Role::Product, 10.0);
        let gas = (Some(byproduct::GAS), Role::Byproduct, 5.0);
        assert_eq!(items(&window), [oil, residue, gas]);
        window.click(&remove(0));
        assert_eq!(items(&window), [residue, gas]);
        assert!(!window.has(&remove(0)));
    }

    #[test]
    fn creating_an_alternate() {
        let mut window = Window::open(WIDE, FRAME);
        window.click("alternate");
        assert_ne!(window.app().page(), FRAME);
        assert_eq!(recipe(&window).name, "Modular Frame (copy)");
        assert_eq!(recipe(&window).machine, Some(ASSEMBLER));
        assert_eq!(items(&window), [(Some(MODULAR_FRAME), Role::Product, 0.0)]);
        window.0.state.back();
        assert_eq!(window.app().page(), FRAME);
    }

    #[test]
    fn no_alternate_without_a_product() {
        let page = Page::Recipes(Some(half_filled::EMPTY_RECIPE));
        let mut window = Window::open_plan(half_filled::plan(), WIDE, page);
        window.click("alternate");
        assert_eq!(window.app().plan, half_filled::plan());
        assert_eq!(window.app().page(), page);
    }

    #[test]
    fn deleting_and_collapsing() {
        let mut window = Window::open(WIDE, Page::Recipes(None));
        window.click(&FRAME.key());
        assert_eq!(window.fill(&FRAME.key()), theme().raised);
        window.click("delete");
        assert!(!window.has("alternate"));
        window.click("delete-confirm");
        assert!(!window.app().plan.recipes.contains_key(&MAKE_MODULAR_FRAME));
        assert_eq!(window.app().page(), Page::Recipes(None));

        window.click("group-Standard Parts");
        assert!(!window.has(&Page::Recipes(Some(MAKE_SCREWS)).key()));
        assert!(window.has(&Page::Recipes(Some(MAKE_IRON_INGOT)).key()));
    }

    #[test]
    fn arriving_from_a_part_or_machine() {
        for from in [
            Page::Parts(Some(MODULAR_FRAME)),
            Page::Machines(Some(ASSEMBLER)),
        ] {
            let mut window = Window::open(WIDE, from);
            window.click(&FRAME.key());
            assert_eq!(window.app().page(), FRAME);
            assert!(window.has(&FieldId::RecipeName(MAKE_MODULAR_FRAME).key()));
        }
    }

    #[test]
    fn a_deleted_machine_leaves_an_empty_dropdown() {
        let mut window = Window::open(WIDE, FRAME);
        let edit = Edit::Delete(Record::Machine(ASSEMBLER));
        window.0.state.edit(edit);
        window.settle();
        assert_eq!(recipe(&window).machine, None);
        assert_eq!(window.app().page(), FRAME);
        choose(&mut window, "machine", CONSTRUCTOR);
        assert_eq!(recipe(&window).machine, Some(CONSTRUCTOR));
    }
}
