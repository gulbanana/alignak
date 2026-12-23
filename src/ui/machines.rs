//! The Machines page. A placeholder: names only.

use rune::{El, col};

use super::Ui;
use super::field::FieldId;
use super::theme::{BODY, theme, words};
use super::widgets::blocks;
use crate::app::Page;
use crate::model::MachineId;
use crate::model::edit::Record;
use crate::model::query::grouped_machines;

pub fn view(ui: &Ui, selected: Option<MachineId>) -> El {
    let plan = &ui.app.plan;
    let list = ui.list(grouped_machines(plan), |id| {
        let name = &plan.machines[&id].name;
        let content = col()
            .w_full()
            .padding(8.0)
            .child(words(name, BODY, theme().text));
        ui.list_row(Page::Machines(Some(id)), name, content)
    });
    ui.list_and_detail(list, selected.map(|id| detail(ui, id)))
}

fn detail(ui: &Ui, id: MachineId) -> El {
    blocks([
        ui.labelled("name", "Name", ui.field(FieldId::MachineName(id))),
        ui.delete_bar(Record::Machine(id), None),
    ])
}
