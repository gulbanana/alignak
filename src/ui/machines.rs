//! The Machines page.

use rune::{El, row};

use super::Ui;
use super::field::FieldId;
use super::theme::CELL_GAP;
use super::widgets::{SPECIAL_OUTPUTS, blocks, share};
use crate::model::MachineId;
use crate::model::edit::{Edit, MachineEdit, Record};
use crate::model::query::{Icon, grouped_machines, machines_in_use, recipes_on};

pub fn view(ui: &Ui, selected: Option<MachineId>) -> El {
    let plan = &ui.app.plan;
    let in_use = machines_in_use(plan);
    let list = ui.list(grouped_machines(plan), |id| {
        ui.machine_row(id, in_use.get(&id).copied().unwrap_or(0))
    });
    ui.list_and_detail(list, selected.map(|id| detail(ui, id)))
}

fn detail(ui: &Ui, id: MachineId) -> El {
    let plan = &ui.app.plan;
    let names = [
        ui.labelled("name", "Name", ui.field(FieldId::MachineName(id))),
        ui.labelled("plural", "Plural", ui.field(FieldId::MachinePlural(id))),
    ];
    let names = row().w_full().gap(CELL_GAP).children(names.map(share));
    let power = ui.field(FieldId::MachineMegawatts(id));
    let power = ui.labelled("power", "Power Usage (MW)", power);
    let special = ui.dropdown(
        "special-output",
        "Special output",
        Some(plan.machines[&id].special_output),
        || SPECIAL_OUTPUTS.to_vec(),
        move |output| Edit::Machine(id, MachineEdit::SpecialOutput(output)),
    );
    let special = ui.beside_delete(Record::Machine(id), special);
    let special = ui.labelled("special", "Special Output", special);
    let fields = [names, power, special];
    let top = ui.portrait(Record::Machine(id), Icon::Machine(id), fields);
    let recipes = ui.recipe_links("recipes", "Recipes", recipes_on(plan, id));
    blocks([top].into_iter().chain(recipes))
}

#[cfg(test)]
mod tests {
    use rune::Key;

    use super::*;
    use crate::app::Page;
    use crate::fixtures::generator;
    use crate::fixtures::main::*;
    use crate::model::{Machine, SpecialOutput};
    use crate::ui::testing::{NARROW, WIDE, Window, option, picture};

    #[test]
    fn adding_editing_and_deleting() {
        let mut window = Window::open(NARROW, Page::Machines(None));
        window.click("add");
        let Page::Machines(Some(id)) = window.app().page() else {
            panic!("the new machine is selected");
        };
        assert_eq!(window.app().plan.machines[&id], Machine::default());
        assert!(!window.has("recipes"));

        for (field, text) in [
            (FieldId::MachineName(id), "Mill"),
            (FieldId::MachinePlural(id), "Mills"),
            (FieldId::MachineMegawatts(id), "-1,0"),
        ] {
            window.click_field(field);
            window.retype(text);
        }
        window.press(Key::Enter);
        window.retype("1.5");
        window.press(Key::Enter);
        let expected = Machine {
            name: "Mill".into(),
            plural: "Mills".into(),
            megawatts: -10,
            ..Machine::default()
        };
        assert_eq!(window.app().plan.machines[&id], expected);

        window.click("delete");
        window.click("delete-confirm");
        assert!(!window.app().plan.machines.contains_key(&id));
        assert_eq!(window.app().page(), Page::Machines(None));
    }

    #[test]
    fn selecting_and_collapsing() {
        let smelter = Page::Machines(Some(SMELTER));
        let mut window = Window::open(NARROW, Page::Machines(None));
        window.click(&smelter.key());
        assert_eq!(window.app().page(), smelter);
        window.click("group-Machines");
        assert!(!window.has(&smelter.key()));
        assert!(window.has("add"));
        window.click("group-Machines");
        assert!(window.has(&smelter.key()));
    }

    #[test]
    fn special_outputs_can_be_set_and_taken_away() {
        let mut window = Window::open(WIDE, Page::Machines(Some(SMELTER)));
        for output in [Some(SpecialOutput::Coupons), None] {
            window.click("special-output-trigger");
            window.click(&option("special-output", output));
            assert_eq!(window.app().plan.machines[&SMELTER].special_output, output);
        }
    }

    #[test]
    fn a_recipe_is_a_link() {
        let page = Page::Machines(Some(generator::COAL_GENERATOR));
        let mut window = Window::open_plan(generator::plan(), NARROW, page);
        let recipe = Page::Recipes(Some(generator::BURN_COAL));
        window.click(&format!("recipes/{}", recipe.key()));
        assert_eq!(window.app().page(), recipe);
    }

    #[test]
    fn choosing_an_icon() {
        let path = std::env::temp_dir().join(format!("alignak-machine-{}.png", std::process::id()));
        let png = picture(8, 8, [0, 0, 200, 255]);
        std::fs::write(&path, &png).unwrap();
        let mut window = Window::open(NARROW, Page::Machines(Some(SMELTER)));
        window.click("icon");
        window.choose_file(Some(&path));
        std::fs::remove_file(&path).unwrap();
        let icon = &window.app().plan.machines[&SMELTER].icon;
        assert_eq!(icon.as_deref(), Some(&png[..]));
    }
}
