//! The Parts page.

use rune::El;

use super::Ui;
use super::field::FieldId;
use super::widgets::blocks;
use crate::model::PartId;
use crate::model::edit::Record;
use crate::model::query::{Icon, grouped_parts, part_summaries, recipes_making, recipes_using};

pub fn view(ui: &Ui, selected: Option<PartId>) -> El {
    let plan = &ui.app.plan;
    let summaries = part_summaries(plan);
    let list = ui.list(grouped_parts(plan), |id| {
        ui.part_row(id, summaries.get(&id))
    });
    ui.list_and_detail(list, selected.map(|id| detail(ui, id)))
}

fn detail(ui: &Ui, id: PartId) -> El {
    let plan = &ui.app.plan;
    let name = ui.labelled("name", "Name", ui.field(FieldId::PartName(id)));
    let category = ui.field(FieldId::PartCategory(id));
    let category = ui.beside_delete(Record::Part(id), category);
    let category = ui.labelled("category", "Category", category);
    let top = ui.portrait(Record::Part(id), Icon::Part(id), [name, category]);
    let lists = [
        ui.recipe_links("recipes", "Recipes", recipes_making(plan, id)),
        ui.recipe_links("used-in", "Used In", recipes_using(plan, id)),
    ];
    blocks([top].into_iter().chain(lists.into_iter().flatten()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rune::Key;
    use rune::prefs::Prefs;

    use super::*;
    use crate::app::{App, Page, Tab};
    use crate::fixtures::byproduct;
    use crate::fixtures::main::*;
    use crate::model::edit::Edit;
    use crate::model::{Part, Plan, RecipeId};
    use crate::ui::testing::{NARROW, WIDE, Window, picture};
    use crate::ui::theme::theme;

    const PLATE: Page = Page::Parts(Some(IRON_PLATE));

    /// Where a list of recipes links to one.
    fn link(list: &str, recipe: RecipeId) -> String {
        format!("{list}/{}", Page::Recipes(Some(recipe)).key())
    }

    #[test]
    fn adding_editing_and_deleting() {
        let mut window = Window::open(NARROW, Page::Parts(None));
        window.click("add");
        let Page::Parts(Some(id)) = window.app().page() else {
            panic!("the new part is selected");
        };
        assert_eq!(window.app().plan.parts[&id], Part::default());

        window.click_field(FieldId::PartName(id));
        window.retype("Wire");
        window.click_field(FieldId::PartCategory(id));
        window.retype("Wires");
        window.press(Key::Enter);
        let part = &window.app().plan.parts[&id];
        assert_eq!((&*part.name, &*part.category), ("Wire", "Wires"));
        assert!(window.has("group-Wires"));

        window.click("delete");
        window.click("delete-cancel");
        window.click("delete");
        window.click("delete-confirm");
        assert!(!window.app().plan.parts.contains_key(&id));
        assert_eq!(window.app().page(), Page::Parts(None));
    }

    #[test]
    fn selecting_and_collapsing() {
        let mut window = Window::open(WIDE, Page::Parts(None));
        window.click(&PLATE.key());
        assert_eq!(window.app().page(), PLATE);
        assert_eq!(window.fill(&PLATE.key()), theme().raised);

        window.click("group-Standard Parts");
        assert!(!window.has(&PLATE.key()));
        assert!(window.has(&Page::Parts(Some(IRON_ORE)).key()));
        assert!(window.app().is_collapsed(Tab::Parts, "Standard Parts"));
        // The details stay.
        assert!(window.has(&FieldId::PartName(IRON_PLATE).key()));
        window.click("group-Standard Parts");
        assert!(window.has(&PLATE.key()));
    }

    #[test]
    fn recipe_lists_include_byproducts_and_hide_when_empty() {
        for (part, made, used) in [
            (byproduct::CRUDE_OIL, false, true),
            (byproduct::PLASTIC, true, false),
            (byproduct::RESIDUE, true, false),
        ] {
            let window = Window::open_plan(byproduct::plan(), WIDE, Page::Parts(Some(part)));
            assert_eq!(window.has("recipes"), made, "{part:?}");
            assert_eq!(window.has("used-in"), used, "{part:?}");
            let list = if made { "recipes" } else { "used-in" };
            assert!(window.has(&link(list, byproduct::MAKE_PLASTIC)));
        }
        let mut window = Window::open(WIDE, Page::Parts(None));
        window.click("add");
        assert!(!window.has("recipes") && !window.has("used-in"));
    }

    #[test]
    fn a_recipe_is_a_link() {
        let mut window = Window::open(WIDE, PLATE);
        assert!(window.has(&link("used-in", BOLTED_IRON_PLATE)));
        let recipe = Page::Recipes(Some(MAKE_IRON_PLATE));
        let link = recipe.key();
        window.point(1.0, 1.0);
        assert_eq!(window.fill(&link), theme().content);
        let (x, y) = window.place(&link).unwrap();
        window.point(x, y);
        assert_eq!(window.fill(&link), theme().raised);

        window.click(&link);
        assert_eq!(window.app().page(), recipe);
        window.0.state.back();
        assert_eq!(window.app().page(), PLATE);
    }

    /// A folder of files to choose from, deleted afterwards.
    struct Files(PathBuf);

    impl Files {
        fn new(test: &str) -> Self {
            let folder = format!("alignak-icons-{test}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn file(&self, name: &str, content: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn icon(plan: &Plan) -> Option<&[u8]> {
        plan.parts[&IRON_PLATE].icon.as_deref()
    }

    #[test]
    fn choosing_an_icon() {
        let files = Files::new("choose");
        let large = files.file("large.png", &picture(300, 150, [200, 0, 0, 255]));
        let mut window = Window::open(WIDE, PLATE);
        window.click("icon");
        window.choose_file(None);
        assert_eq!(icon(&window.app().plan), None);

        window.click("icon");
        window.choose_file(Some(&large));
        let expected = picture(128, 64, [200, 0, 0, 255]);
        assert_eq!(icon(&window.app().plan), Some(&expected[..]));
        assert!(!window.has("icon-error"));
    }

    #[test]
    fn a_file_that_is_no_picture_changes_nothing() {
        let files = Files::new("bad");
        let corrupt = files.file("corrupt.png", b"\x89PNG\r\n\x1a\nnonsense");
        for path in [corrupt, files.0.join("missing.png")] {
            let mut window = Window::open(WIDE, PLATE);
            window.click("icon");
            window.choose_file(Some(&path));
            assert_eq!(window.app().plan, plan());
            assert!(window.has("icon-error"));
            let (_, error) = window.app().icon_error.as_ref().unwrap();
            assert!(error.contains(path.file_name().unwrap().to_str().unwrap()));
        }
    }

    #[test]
    fn an_icon_error_goes_with_the_item_or_the_next_attempt() {
        let mut app = App::new(plan(), Prefs::memory());
        app.go(PLATE);
        let error = || Some((Record::Part(IRON_PLATE), "no".into()));
        app.icon_error = error();
        let mut window = Window::show(app, WIDE);
        assert!(window.has("icon-error"));
        window.click("icon");
        assert!(!window.has("icon-error"));

        window.0.state.icon_error = error();
        window.0.state.go(Page::Parts(Some(SCREWS)));
        assert_eq!(window.app().icon_error, None);
    }

    #[test]
    fn an_icon_goes_to_the_item_it_was_chosen_for_or_nowhere() {
        let files = Files::new("late");
        let path = files.file("small.png", &picture(8, 8, [0, 0, 200, 255]));
        let mut window = Window::open(WIDE, PLATE);
        window.click("icon");
        window.0.state.go(Page::Parts(Some(SCREWS)));
        window.choose_file(Some(&path));
        let mut expected = plan();
        expected.parts.get_mut(&IRON_PLATE).unwrap().icon =
            Some(picture(8, 8, [0, 0, 200, 255]).into());
        assert_eq!(window.app().plan, expected);
        assert_eq!(window.app().page(), Page::Parts(Some(SCREWS)));

        window.click("icon");
        window.0.state.edit(Edit::Delete(Record::Part(SCREWS)));
        let expected = window.app().plan.clone();
        window.choose_file(Some(&path));
        assert_eq!(window.app().plan, expected);
    }
}
