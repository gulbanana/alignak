//! The Recipes page. A placeholder: names only.

use rune::{El, col};

use super::Ui;
use super::field::FieldId;
use super::theme::{BODY, theme, words};
use super::widgets::blocks;
use crate::app::Page;
use crate::model::RecipeId;
use crate::model::edit::Record;
use crate::model::query::grouped_recipes;

pub fn view(ui: &Ui, selected: Option<RecipeId>) -> El {
    let plan = &ui.app.plan;
    let list = ui.list(grouped_recipes(plan), |id| {
        let name = &plan.recipes[&id].name;
        let content = col()
            .w_full()
            .padding(8.0)
            .child(words(name, BODY, theme().text));
        ui.list_row(Page::Recipes(Some(id)), name, content)
    });
    ui.list_and_detail(list, selected.map(|id| detail(ui, id)))
}

fn detail(ui: &Ui, id: RecipeId) -> El {
    blocks([
        ui.labelled("name", "Name", ui.field(FieldId::RecipeName(id))),
        ui.delete_bar(Record::Recipe(id), None),
    ])
}
