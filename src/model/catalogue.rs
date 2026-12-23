//! What the game says about its parts, machines and recipes, and the edits that bring a plan into
//! line with it.

use std::collections::{BTreeSet, HashMap};

use super::edit::{Edit, ItemEdit, MachineEdit, PartEdit, RecipeEdit, Record};
use super::*;

/// The game's parts, machines and recipes. IDs are the game's class names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalogue {
    pub parts: Vec<GamePart>,
    pub machines: Vec<GameMachine>,
    /// Standard recipes come before alternates, so that a facility steps through them that way.
    pub recipes: Vec<GameRecipe>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GamePart {
    pub id: String,
    pub name: String,
    pub category: String,
    pub icon: Option<Png>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameMachine {
    pub id: String,
    pub name: String,
    pub plural: String,
    pub icon: Option<Png>,
    pub megawatts: i32,
    pub special_output: Option<SpecialOutput>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameRecipe {
    pub id: String,
    pub name: String,
    pub machine: String,
    /// The game's IDs for parts, and rates per minute.
    pub ingredients: Vec<(String, f64)>,
    /// The first is the product and the rest are byproducts.
    pub products: Vec<(String, f64)>,
}

impl Catalogue {
    /// The edits that add what the plan lacks and correct what it has, in the order to apply them.
    ///
    /// Something imported before is found by its game ID, and something entered by hand by its
    /// name. Names, categories, plurals and icons already in the plan are the user's, and stay.
    /// Power, special outputs, and recipes' machines and items are the game's. Nothing is deleted
    /// but items that a recipe no longer has.
    ///
    /// A recipe that mentions something missing from the catalogue goes without it.
    pub fn edits(&self, plan: &Plan, mut new_id: impl FnMut() -> Uuid) -> Vec<Edit> {
        let mut edits = Vec::new();

        let mut parts = HashMap::new();
        let entries = plan.parts.iter();
        let mut known = Known::new(entries.map(|(&id, part)| (id, &part.game_id, &part.name)));
        for part in &self.parts {
            let found = known.take(&part.id, &part.name);
            let id = found.unwrap_or_else(|| PartId(new_id()));
            parts.insert(part.id.as_str(), id);
            if found.is_none() {
                edits.push(Edit::AddPart(id));
            }
            let mut edit = |edit| edits.push(Edit::Part(id, edit));
            if found.is_none() {
                edit(PartEdit::Name(part.name.clone()));
                edit(PartEdit::Category(part.category.clone()));
            }
            edit(PartEdit::GameId(part.id.clone()));
            let has_icon = found.is_some_and(|id| plan.parts[&id].icon.is_some());
            if let (Some(icon), false) = (&part.icon, has_icon) {
                edit(PartEdit::Icon(icon.clone()));
            }
        }

        let mut machines = HashMap::new();
        let entries = plan.machines.iter();
        let mut known = Known::new(entries.map(|(&id, m)| (id, &m.game_id, &m.name)));
        for machine in &self.machines {
            let found = known.take(&machine.id, &machine.name);
            let id = found.unwrap_or_else(|| MachineId(new_id()));
            machines.insert(machine.id.as_str(), id);
            if found.is_none() {
                edits.push(Edit::AddMachine(id));
            }
            let mut edit = |edit| edits.push(Edit::Machine(id, edit));
            if found.is_none() {
                edit(MachineEdit::Name(machine.name.clone()));
                edit(MachineEdit::Plural(machine.plural.clone()));
            }
            edit(MachineEdit::GameId(machine.id.clone()));
            edit(MachineEdit::Megawatts(machine.megawatts));
            edit(MachineEdit::SpecialOutput(machine.special_output));
            let has_icon = found.is_some_and(|id| plan.machines[&id].icon.is_some());
            if let (Some(icon), false) = (&machine.icon, has_icon) {
                edit(MachineEdit::Icon(icon.clone()));
            }
        }

        let entries = plan.recipes.iter();
        let mut known = Known::new(entries.map(|(&id, r)| (id, &r.game_id, &r.name)));
        for recipe in &self.recipes {
            let found = known.take(&recipe.id, &recipe.name);
            let id = found.unwrap_or_else(|| RecipeId(new_id()));
            if found.is_none() {
                edits.push(Edit::AddRecipe(id));
                edits.push(Edit::Recipe(id, RecipeEdit::Name(recipe.name.clone())));
            }
            edits.push(Edit::Recipe(id, RecipeEdit::GameId(recipe.id.clone())));
            if let Some(&machine) = machines.get(recipe.machine.as_str()) {
                edits.push(Edit::Recipe(id, RecipeEdit::Machine(machine)));
            }

            let has = |ingredients: bool| {
                let mut items: Vec<_> = found
                    .iter()
                    .flat_map(|id| &plan.recipes[id].items)
                    .filter(|(_, item)| (item.role == Role::Ingredient) == ingredients)
                    .map(|(&item_id, item)| (item.role == Role::Byproduct, item_id))
                    .collect();
                // The product may not have the lowest ID.
                items.sort();
                items.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
            };
            for (old, new, add) in [
                (
                    has(true),
                    &recipe.ingredients,
                    Edit::AddIngredient as fn(_, _) -> _,
                ),
                (has(false), &recipe.products, Edit::AddProduct),
            ] {
                let new = new
                    .iter()
                    .filter_map(|(part, rate)| Some((*parts.get(part.as_str())?, *rate)));
                let mut old = old.into_iter();
                for (part, rate) in new {
                    let item = old.next().unwrap_or_else(|| {
                        let item = ItemId(new_id());
                        edits.push(add(id, item));
                        item
                    });
                    edits.push(Edit::Item(id, item, ItemEdit::Part(part)));
                    edits.push(Edit::Item(id, item, ItemEdit::Rate(rate)));
                }
                // Last first, because deleting a product promotes a byproduct.
                for item in old.rev() {
                    edits.push(Edit::Delete(Record::Item(id, item)));
                }
            }
        }
        edits
    }
}

/// The plan's records of one kind, by what an import can recognise them by.
struct Known<I> {
    game_ids: HashMap<String, I>,
    /// In lower case, and only of records without a game ID.
    names: HashMap<String, I>,
    taken: BTreeSet<I>,
}

impl<I: Copy + Ord> Known<I> {
    fn new<'p>(records: impl Iterator<Item = (I, &'p Option<String>, &'p String)>) -> Self {
        let mut known = Self {
            game_ids: HashMap::new(),
            names: HashMap::new(),
            taken: BTreeSet::new(),
        };
        for (id, game_id, name) in records {
            match game_id {
                Some(game_id) => known.game_ids.entry(game_id.clone()).or_insert(id),
                None => known.names.entry(name.to_lowercase()).or_insert(id),
            };
        }
        known
    }

    /// The record for something in the game. No record is given out twice.
    fn take(&mut self, game_id: &str, name: &str) -> Option<I> {
        let by_name = || self.names.get(&name.to_lowercase());
        let id = *self.game_ids.get(game_id).or_else(by_name)?;
        self.taken.insert(id).then_some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::main;

    fn part(id: &str, name: &str) -> GamePart {
        GamePart {
            id: id.into(),
            name: name.into(),
            category: "Standard Parts".into(),
            icon: Some([1].into()),
        }
    }

    fn items(items: &[(&str, f64)]) -> Vec<(String, f64)> {
        items.iter().map(|&(id, rate)| (id.into(), rate)).collect()
    }

    fn catalogue() -> Catalogue {
        Catalogue {
            parts: vec![
                part("Ore", "Iron Ore"),
                part("Ingot", "Iron Ingot"),
                part("Slag", "Slag"),
            ],
            machines: vec![GameMachine {
                id: "Smelter".into(),
                name: "Smelter".into(),
                plural: "Smelters".into(),
                icon: Some([2].into()),
                megawatts: 5,
                special_output: None,
            }],
            recipes: vec![GameRecipe {
                id: "Smelt".into(),
                name: "Iron Ingot".into(),
                machine: "Smelter".into(),
                ingredients: items(&[("Ore", 45.0)]),
                products: items(&[("Ingot", 30.0), ("Slag", 5.0)]),
            }],
        }
    }

    /// Imports, and returns whether anything changed. No edit may be refused.
    fn import(plan: &mut Plan, catalogue: &Catalogue) -> bool {
        let used = plan.parts.len() + plan.recipes.len() + plan.machines.len();
        // Later than any fixture, as a new ID would be.
        let mut next = (1 << 120) + used as u128 * 0x100;
        let edits = catalogue.edits(plan, || {
            next += 1;
            Uuid::from_u128(next)
        });
        let mut changed = false;
        for edit in edits {
            let label = format!("{edit:?}");
            changed |= !plan.apply(edit).expect(&label).is_empty();
        }
        changed
    }

    /// A recipe's items as part names, roles and rates.
    fn made_of<'p>(plan: &'p Plan, recipe: &'p Recipe) -> Vec<(&'p str, Role, f64)> {
        let name = |part: Option<PartId>| plan.parts[&part.unwrap()].name.as_str();
        let items = recipe.items.values();
        items.map(|i| (name(i.part), i.role, i.rate)).collect()
    }

    const SMELTED: [(&str, Role, f64); 3] = [
        ("Iron Ore", Role::Ingredient, 45.0),
        ("Iron Ingot", Role::Product, 30.0),
        ("Slag", Role::Byproduct, 5.0),
    ];

    #[test]
    fn an_empty_plan_gets_everything_once() {
        let mut plan = Plan::default();
        assert!(import(&mut plan, &catalogue()));
        assert_eq!((plan.parts.len(), plan.machines.len()), (3, 1));
        let (id, machine) = plan.machines.first_key_value().unwrap();
        assert_eq!((machine.plural(), machine.megawatts), ("Smelters", 5));
        let recipe = plan.recipes.values().next().unwrap();
        assert_eq!(recipe.machine, Some(*id));
        assert_eq!(made_of(&plan, recipe), SMELTED);

        let before = plan.clone();
        assert!(!import(&mut plan, &catalogue()));
        assert_eq!(plan, before);
    }

    #[test]
    fn what_was_entered_by_hand_is_recognised_by_name() {
        let mut plan = main::plan();
        let count = (plan.parts.len(), plan.machines.len(), plan.recipes.len());
        import(&mut plan, &catalogue());
        // Only slag is new.
        let now = (plan.parts.len(), plan.machines.len(), plan.recipes.len());
        assert_eq!(now, (count.0 + 1, count.1, count.2));
        assert_eq!(plan.machines[&main::SMELTER].megawatts, 5);
        let recipe = &plan.recipes[&main::MAKE_IRON_INGOT];
        assert_eq!(recipe.game_id.as_deref(), Some("Smelt"));
        assert_eq!(made_of(&plan, recipe), SMELTED);
        assert!(!import(&mut plan, &catalogue()));
    }

    #[test]
    fn the_users_names_categories_and_icons_stay() {
        let mut plan = Plan::default();
        import(&mut plan, &catalogue());
        let id = *plan.parts.first_key_value().unwrap().0;
        for edit in [
            PartEdit::Name("Rust".into()),
            PartEdit::Category("Mine".into()),
            PartEdit::Icon([9].into()),
        ] {
            plan.apply(Edit::Part(id, edit)).unwrap();
        }
        let before = plan.clone();
        assert!(!import(&mut plan, &catalogue()));
        assert_eq!(plan, before);
    }

    #[test]
    fn a_missing_icon_is_filled_in_later() {
        let mut without = catalogue();
        without.parts.iter_mut().for_each(|part| part.icon = None);
        let mut plan = Plan::default();
        import(&mut plan, &without);
        assert!(plan.parts.values().all(|part| part.icon.is_none()));
        assert!(import(&mut plan, &catalogue()));
        assert!(plan.parts.values().all(|part| part.icon.is_some()));
    }

    #[test]
    fn a_recipe_the_game_changed_is_corrected() {
        let mut plan = Plan::default();
        import(&mut plan, &catalogue());
        let mut newer = catalogue();
        newer.recipes[0].ingredients = items(&[("Slag", 1.0), ("Ore", 2.0)]);
        newer.recipes[0].products = items(&[("Ingot", 3.0)]);
        import(&mut plan, &newer);
        let recipe = plan.recipes.values().next().unwrap();
        let mut made_of = made_of(&plan, recipe);
        made_of.sort_by(|a, b| a.2.total_cmp(&b.2));
        let expected = [
            ("Slag", Role::Ingredient, 1.0),
            ("Iron Ore", Role::Ingredient, 2.0),
            ("Iron Ingot", Role::Product, 3.0),
        ];
        assert_eq!(made_of, expected);

        newer.recipes[0].products.clear();
        import(&mut plan, &newer);
        assert!(plan.recipes.values().next().unwrap().product().is_none());
    }

    #[test]
    fn a_name_the_game_uses_twice_makes_two_records() {
        let mut catalogue = catalogue();
        catalogue.parts.push(part("Ore2", "Iron Ore"));
        let mut plan = main::plan();
        let count = plan.parts.len();
        import(&mut plan, &catalogue);
        assert_eq!(plan.parts.len(), count + 2);
        assert!(!import(&mut plan, &catalogue));
    }
}
