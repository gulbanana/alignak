//! What each page lists, in the order it lists it.
//!
//! Text is compared without regard to case. Ties are broken by exact text between categories, and
//! by ID between names.

use super::balance::{Balance, Rates, process_rates};
use super::*;

/// A run of list rows under one header.
#[derive(Clone, Debug, PartialEq)]
pub struct Group<'a, T> {
    pub category: &'a str,
    pub ids: Vec<T>,
}

pub fn sorted_parts(plan: &Plan) -> Vec<PartId> {
    let mut ids: Vec<_> = plan.parts.keys().copied().collect();
    ids.sort_by_cached_key(|&id| part_key(plan, id));
    ids
}

pub fn sorted_machines(plan: &Plan) -> Vec<MachineId> {
    let mut ids: Vec<_> = plan.machines.keys().copied().collect();
    ids.sort_by_cached_key(|id| {
        let machine = &plan.machines[id];
        (machine.megawatts, machine.name.to_lowercase(), *id)
    });
    ids
}

pub fn sorted_recipes(plan: &Plan) -> Vec<RecipeId> {
    let mut ids: Vec<_> = plan.recipes.keys().copied().collect();
    ids.sort_by_cached_key(|id| {
        let recipe = &plan.recipes[id];
        let product = product_part(plan, recipe).map_or("", |part| &part.name);
        (
            category_key(recipe_category(plan, recipe)),
            product.to_lowercase(),
            recipe.name.to_lowercase(),
            *id,
        )
    });
    ids
}

pub fn sorted_facilities(plan: &Plan) -> Vec<FacilityId> {
    let mut ids: Vec<_> = plan.facilities.keys().copied().collect();
    ids.sort_by_cached_key(|id| {
        let facility = &plan.facilities[id];
        (
            category_key(&facility.category),
            facility.name.to_lowercase(),
            *id,
        )
    });
    ids
}

pub fn grouped_parts(plan: &Plan) -> Vec<Group<'_, PartId>> {
    group(sorted_parts(plan), |id| &plan.parts[&id].category)
}

pub fn grouped_machines(plan: &Plan) -> Vec<Group<'_, MachineId>> {
    group(sorted_machines(plan), |_| "Machines")
}

pub fn grouped_recipes(plan: &Plan) -> Vec<Group<'_, RecipeId>> {
    group(sorted_recipes(plan), |id| {
        recipe_category(plan, &plan.recipes[&id])
    })
}

pub fn grouped_facilities(plan: &Plan) -> Vec<Group<'_, FacilityId>> {
    group(sorted_facilities(plan), |id| &plan.facilities[&id].category)
}

fn group<'a, T: Copy>(sorted: Vec<T>, category: impl Fn(T) -> &'a str) -> Vec<Group<'a, T>> {
    sorted
        .chunk_by(|&a, &b| category(a) == category(b))
        .map(|ids| Group {
            category: category(ids[0]),
            ids: ids.to_vec(),
        })
        .collect()
}

/// Recipes with the part as product or byproduct, in list order.
pub fn recipes_making(plan: &Plan, part: PartId) -> Vec<RecipeId> {
    recipes_with_item(plan, |item| {
        item.part == Some(part) && item.role != Role::Ingredient
    })
}

/// Recipes with the part as an ingredient, in list order.
pub fn recipes_using(plan: &Plan, part: PartId) -> Vec<RecipeId> {
    recipes_with_item(plan, |item| {
        item.part == Some(part) && item.role == Role::Ingredient
    })
}

fn recipes_with_item(plan: &Plan, wanted: impl Fn(&Item) -> bool) -> Vec<RecipeId> {
    let mut ids = sorted_recipes(plan);
    ids.retain(|id| plan.recipes[id].items.values().any(&wanted));
    ids
}

/// Recipes that run on the machine, in list order.
pub fn recipes_on(plan: &Plan, machine: MachineId) -> Vec<RecipeId> {
    let mut ids = sorted_recipes(plan);
    ids.retain(|id| plan.recipes[id].machine == Some(machine));
    ids
}

/// What a part's row shows besides the part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartSummary {
    /// Machines with a recipe for the part, as product or byproduct, in the order of the recipes.
    pub machines: Vec<MachineId>,
    /// How much all facilities make per minute, whatever they use of it.
    pub made: f64,
}

/// Every part that a recipe makes. All at once, as going through the recipes for each row would be
/// slow.
pub fn part_summaries(plan: &Plan) -> BTreeMap<PartId, PartSummary> {
    let mut summaries: BTreeMap<PartId, PartSummary> = BTreeMap::new();
    for id in sorted_recipes(plan) {
        let recipe = &plan.recipes[&id];
        let Some(machine) = recipe.machine else {
            continue;
        };
        let made = recipe
            .items
            .values()
            .filter(|item| item.role != Role::Ingredient);
        for part in made.filter_map(|item| item.part) {
            let machines = &mut summaries.entry(part).or_default().machines;
            if !machines.contains(&machine) {
                machines.push(machine);
            }
        }
    }
    for process in plan.facilities.values().flat_map(|f| f.processes.values()) {
        for (part, rate) in process_rates(plan, process) {
            if rate > 0.0 {
                summaries.entry(part).or_default().made += rate;
            }
        }
    }
    summaries
}

/// How many of each machine all facilities need. Each process is rounded up to whole machines.
pub fn machines_in_use(plan: &Plan) -> BTreeMap<MachineId, u64> {
    let mut counts: BTreeMap<MachineId, u64> = BTreeMap::new();
    for process in plan.facilities.values().flat_map(|f| f.processes.values()) {
        if let Some(machine) = plan.recipe_of(process).and_then(|recipe| recipe.machine) {
            let count = counts.entry(machine).or_default();
            *count = count.saturating_add(process.whole_machines());
        }
    }
    counts
}

/// The parts a facility can send: what it receives and what its recipes make. Sorted.
pub fn local_parts(plan: &Plan, facility: FacilityId) -> Vec<PartId> {
    let received = plan
        .inputs(facility)
        .filter_map(|(_, transfer)| transfer.part);
    let made = plan
        .processes(facility)
        .filter_map(|process| plan.recipe_of(process))
        .flat_map(|recipe| recipe.items.values())
        .filter(|item| item.role != Role::Ingredient)
        .filter_map(|item| item.part);
    let mut ids: Vec<_> = received.chain(made).collect();
    ids.sort_by_cached_key(|&id| part_key(plan, id));
    ids.dedup();
    ids
}

/// The recipes before and after this one among those with the same product.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alternates {
    pub previous: RecipeId,
    pub next: RecipeId,
}

/// Steps through alternates in ID order, wrapping round. `None` if there are no others.
pub fn alternates(plan: &Plan, recipe: RecipeId) -> Option<Alternates> {
    let part = plan.recipes.get(&recipe)?.product()?.part?;
    let ids: Vec<_> = plan
        .recipes
        .iter()
        .filter(|(_, recipe)| recipe.product().is_some_and(|item| item.part == Some(part)))
        .map(|(&id, _)| id)
        .collect();
    let index = ids.iter().position(|&id| id == recipe)?;
    (ids.len() > 1).then(|| Alternates {
        previous: ids[(index + ids.len() - 1) % ids.len()],
        next: ids[(index + 1) % ids.len()],
    })
}

/// A picture to draw. A part or machine without a picture of its own is drawn as a cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Part(PartId),
    Machine(MachineId),
    Special(SpecialOutput),
    Cross,
}

/// An icon in a recipe or facility row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowIcon {
    pub icon: Icon,
    /// Per minute, for the tooltip.
    pub rate: Option<f64>,
}

impl RowIcon {
    fn part(part: PartId, rate: f64) -> Self {
        Self {
            icon: Icon::Part(part),
            rate: Some(rate),
        }
    }

    fn plain(icon: Icon) -> Self {
        Self { icon, rate: None }
    }
}

/// Never empty.
pub fn recipe_inputs(plan: &Plan, recipe: &Recipe) -> Vec<RowIcon> {
    let icons = item_icons(plan, recipe, Role::Ingredient);
    if icons.is_empty() {
        vec![RowIcon::plain(Icon::Cross)]
    } else {
        icons
    }
}

/// Never empty. The first is the recipe's icon in a dropdown.
pub fn recipe_outputs(plan: &Plan, recipe: &Recipe) -> Vec<RowIcon> {
    let mut icons = item_icons(plan, recipe, Role::Product);
    if icons.is_empty() {
        let special = recipe
            .machine
            .and_then(|id| plan.machines.get(&id))
            .and_then(|machine| machine.special_output);
        return vec![RowIcon::plain(special.map_or(Icon::Cross, Icon::Special))];
    }
    icons.extend(item_icons(plan, recipe, Role::Byproduct));
    icons
}

pub fn recipe_machine(recipe: &Recipe) -> Icon {
    recipe.machine.map_or(Icon::Cross, Icon::Machine)
}

fn item_icons(plan: &Plan, recipe: &Recipe, role: Role) -> Vec<RowIcon> {
    let mut items: Vec<_> = recipe
        .items
        .values()
        .filter(|item| item.role == role)
        .filter_map(|item| Some((item.part?, item.rate)))
        .collect();
    items.sort_by_cached_key(|&(part, _)| part_key(plan, part));
    items
        .into_iter()
        .map(|(part, rate)| RowIcon::part(part, rate))
        .collect()
}

/// Empty if the facility needs nothing, and then the row has no arrow either.
pub fn facility_inputs(plan: &Plan, facility: FacilityId, balance: &Balance) -> Vec<RowIcon> {
    let connected = plan
        .inputs(facility)
        .filter(|(_, transfer)| transfer.from.is_some());
    transfer_icons(connected, &balance.missing)
}

/// Never empty.
pub fn facility_outputs(plan: &Plan, facility: FacilityId, balance: &Balance) -> Vec<RowIcon> {
    let connected = plan
        .outputs(facility)
        .filter(|(_, transfer)| transfer.to.is_some());
    let mut icons = transfer_icons(connected, &balance.excess);

    let mut specials: Vec<SpecialOutput> = Vec::new();
    for process in plan.processes(facility) {
        if let Some(special) = plan
            .machine_of(process)
            .and_then(|machine| machine.special_output)
            && !specials.contains(&special)
        {
            specials.push(special);
        }
    }
    if !icons.is_empty() {
        specials.retain(|&special| special == SpecialOutput::Power);
    }
    icons.extend(
        specials
            .into_iter()
            .map(|special| RowIcon::plain(Icon::Special(special))),
    );
    if icons.is_empty() {
        icons.push(RowIcon::plain(Icon::Cross));
    }
    icons
}

fn transfer_icons<'a>(
    connected: impl Iterator<Item = (TransferId, &'a Transfer)>,
    unconnected: &[(PartId, f64)],
) -> Vec<RowIcon> {
    let mut rates = Rates::default();
    for (_, transfer) in connected {
        if let Some(part) = transfer.part {
            rates.add(part, transfer.rate);
        }
    }
    for &(part, rate) in unconnected {
        rates.add(part, rate);
    }
    rates
        .0
        .into_iter()
        .map(|(part, rate)| RowIcon::part(part, rate))
        .collect()
}

fn product_part<'a>(plan: &'a Plan, recipe: &Recipe) -> Option<&'a Part> {
    plan.parts.get(&recipe.product()?.part?)
}

fn recipe_category<'a>(plan: &'a Plan, recipe: &Recipe) -> &'a str {
    product_part(plan, recipe).map_or("Recipes", |part| &part.category)
}

pub(super) fn category_key(category: &str) -> (String, &str) {
    (category.to_lowercase(), category)
}

fn part_key(plan: &Plan, id: PartId) -> ((String, &str), String, PartId) {
    let part = &plan.parts[&id];
    (category_key(&part.category), part.name.to_lowercase(), id)
}

#[cfg(test)]
mod tests {
    use super::super::balance::balance;
    use super::*;
    use crate::fixtures::{
        alternates as alternates_fixture, byproduct, generator, half_filled, item, main,
        special_outputs,
    };

    fn icons(icons: Vec<RowIcon>) -> Vec<(Icon, Option<f64>)> {
        icons.into_iter().map(|row| (row.icon, row.rate)).collect()
    }

    fn inputs_of(plan: &Plan, facility: FacilityId) -> Vec<RowIcon> {
        facility_inputs(plan, facility, &balance(plan, facility))
    }

    fn outputs_of(plan: &Plan, facility: FacilityId) -> Vec<RowIcon> {
        facility_outputs(plan, facility, &balance(plan, facility))
    }

    fn cross() -> Vec<(Icon, Option<f64>)> {
        vec![(Icon::Cross, None)]
    }

    #[test]
    fn facilities_by_category_then_name() {
        let plan = main::plan();
        let groups: Vec<_> = grouped_facilities(&plan)
            .into_iter()
            .map(|group| (group.category, group.ids))
            .collect();
        assert_eq!(
            groups,
            [
                ("Assembly", vec![main::FRAME_WORKS]),
                ("Basic parts", vec![main::PLATE_MILL, main::ROD_MILL]),
                ("Raw materials", vec![main::IRON_MINE, main::SMELTERY]),
                ("Storage", vec![main::DEPOT]),
            ]
        );
    }

    #[test]
    fn recipes_by_category_then_product_then_name() {
        let plan = main::plan();
        let groups: Vec<_> = grouped_recipes(&plan)
            .into_iter()
            .map(|group| (group.category, group.ids))
            .collect();
        assert_eq!(
            groups,
            [
                ("Ingots", vec![main::MAKE_IRON_INGOT]),
                ("Raw Resources", vec![main::MINE_IRON_ORE]),
                (
                    "Standard Parts",
                    vec![
                        main::MAKE_IRON_PLATE,
                        main::MAKE_IRON_ROD,
                        main::BOLTED_FRAME,
                        main::MAKE_MODULAR_FRAME,
                        main::BOLTED_IRON_PLATE,
                        main::MAKE_REINFORCED_IRON_PLATE,
                        main::CAST_SCREWS,
                        main::MAKE_SCREWS,
                    ]
                ),
            ]
        );
    }

    #[test]
    fn recipes_without_a_product_have_their_own_category() {
        let plan = half_filled::plan();
        let groups: Vec<_> = grouped_recipes(&plan)
            .into_iter()
            .map(|group| (group.category, group.ids))
            .collect();
        // "New Recipe" and then "No Product Part".
        assert_eq!(
            groups,
            [
                (
                    "Recipes",
                    vec![half_filled::EMPTY_RECIPE, half_filled::NO_PRODUCT_PART]
                ),
                ("Standard Parts", vec![half_filled::NO_MACHINE]),
            ]
        );
    }

    #[test]
    fn machines_by_power_then_name() {
        let plan = main::plan();
        let expected = [
            main::CONSTRUCTOR,
            main::SMELTER,
            main::MINER,
            main::ASSEMBLER,
        ];
        assert_eq!(sorted_machines(&plan), expected);
        assert_eq!(
            grouped_machines(&plan),
            [Group {
                category: "Machines",
                ids: expected.to_vec(),
            }]
        );
        assert_eq!(
            sorted_machines(&generator::plan()),
            [generator::COAL_GENERATOR, generator::WATER_EXTRACTOR]
        );
    }

    #[test]
    fn summaries_of_parts() {
        let summaries = part_summaries(&main::plan());
        // Several recipes make screws on the same machine, which is shown once.
        assert_eq!(summaries[&main::SCREWS].machines, [main::CONSTRUCTOR]);
        // What is moved between facilities isn't counted again.
        assert_eq!(summaries[&main::MODULAR_FRAME].made, 10.0);

        let summaries = part_summaries(&generator::plan());
        assert!(!summaries.contains_key(&generator::COAL));
        assert_eq!(summaries[&generator::WATER].made, 600.0);

        let summaries = part_summaries(&byproduct::plan());
        assert_eq!(summaries[&byproduct::RESIDUE].machines.len(), 1);
    }

    #[test]
    fn machines_are_counted_across_facilities() {
        assert_eq!(machines_in_use(&main::plan())[&main::MINER], 4);
        // 2.5 in one facility and 1 in another.
        let counts = machines_in_use(&generator::plan());
        assert_eq!(counts[&generator::COAL_GENERATOR], 4);
    }

    #[test]
    fn case_is_ignored_except_to_separate_categories() {
        let mut plan = main::plan();
        for (id, category, name) in [
            (main::IRON_ORE, "ores", "b"),
            (main::IRON_INGOT, "Ores", "z"),
            (main::IRON_PLATE, "ores", "A"),
            (main::IRON_ROD, "Ores", "same"),
            (main::SCREWS, "Ores", "SAME"),
            (main::REINFORCED_IRON_PLATE, "Zinc", "a"),
            (main::MODULAR_FRAME, "apples", "a"),
        ] {
            let part = plan.parts.get_mut(&id).unwrap();
            part.category = category.into();
            part.name = name.into();
        }
        let groups: Vec<_> = grouped_parts(&plan)
            .into_iter()
            .map(|group| (group.category, group.ids))
            .collect();
        assert_eq!(
            groups,
            [
                ("apples", vec![main::MODULAR_FRAME]),
                ("Ores", vec![main::IRON_ROD, main::SCREWS, main::IRON_INGOT]),
                ("ores", vec![main::IRON_PLATE, main::IRON_ORE]),
                ("Zinc", vec![main::REINFORCED_IRON_PLATE]),
            ]
        );
    }

    #[test]
    fn empty_plan_has_no_groups() {
        assert_eq!(grouped_parts(&Plan::default()), []);
        assert_eq!(grouped_machines(&Plan::default()), []);
    }

    #[test]
    fn recipes_for_a_part_or_machine() {
        let plan = main::plan();
        assert_eq!(
            recipes_making(&plan, main::SCREWS),
            [main::CAST_SCREWS, main::MAKE_SCREWS]
        );
        assert_eq!(
            recipes_using(&plan, main::SCREWS),
            [
                main::BOLTED_FRAME,
                main::BOLTED_IRON_PLATE,
                main::MAKE_REINFORCED_IRON_PLATE
            ]
        );
        assert_eq!(recipes_on(&plan, main::SMELTER), [main::MAKE_IRON_INGOT]);
        // As a byproduct.
        assert_eq!(
            recipes_making(&byproduct::plan(), byproduct::GAS),
            [byproduct::MAKE_PLASTIC]
        );
    }

    #[test]
    fn local_parts_are_received_or_made() {
        let plan = main::plan();
        // The plates and rods arrive, and the rest are made.
        assert_eq!(
            local_parts(&plan, main::FRAME_WORKS),
            [
                main::IRON_PLATE,
                main::IRON_ROD,
                main::MODULAR_FRAME,
                main::REINFORCED_IRON_PLATE,
                main::SCREWS
            ]
        );
        assert_eq!(local_parts(&plan, main::DEPOT), [main::MODULAR_FRAME]);
        assert_eq!(
            local_parts(&byproduct::plan(), byproduct::OIL_WORKS),
            [byproduct::GAS, byproduct::RESIDUE, byproduct::PLASTIC]
        );
        // Received without a source, and made: listed once.
        assert_eq!(
            local_parts(&half_filled::plan(), half_filled::WORKSHOP),
            [half_filled::WIRE]
        );
    }

    #[test]
    fn alternates_wrap_round_in_id_order() {
        use alternates_fixture::{BULK_SCREWS, CAST_SCREWS, MAKE_STEEL_BEAM, STEEL_SCREWS};
        let plan = alternates_fixture::plan();
        for (recipe, previous, next) in [
            (CAST_SCREWS, BULK_SCREWS, STEEL_SCREWS),
            (STEEL_SCREWS, CAST_SCREWS, BULK_SCREWS),
            (BULK_SCREWS, STEEL_SCREWS, CAST_SCREWS),
        ] {
            assert_eq!(
                alternates(&plan, recipe),
                Some(Alternates { previous, next })
            );
        }
        assert_eq!(alternates(&plan, MAKE_STEEL_BEAM), None);
    }

    #[test]
    fn alternates_share_a_product_not_a_byproduct() {
        let mut plan = main::plan();
        assert_eq!(alternates(&plan, main::MAKE_IRON_ROD), None);
        let byproduct = Item {
            part: Some(main::IRON_ROD),
            role: Role::Byproduct,
            rate: 1.0,
        };
        plan.recipes
            .get_mut(&main::MAKE_SCREWS)
            .unwrap()
            .items
            .insert(item(main::MAKE_SCREWS, 2), byproduct);
        assert_eq!(alternates(&plan, main::MAKE_IRON_ROD), None);
        // Nor do two recipes match because neither has a product.
        assert_eq!(
            alternates(&half_filled::plan(), half_filled::EMPTY_RECIPE),
            None
        );
    }

    #[test]
    fn recipe_icons() {
        let plan = main::plan();
        let frame = &plan.recipes[&main::MAKE_MODULAR_FRAME];
        assert_eq!(
            icons(recipe_inputs(&plan, frame)),
            [
                (Icon::Part(main::IRON_ROD), Some(12.0)),
                (Icon::Part(main::REINFORCED_IRON_PLATE), Some(3.0)),
            ]
        );
        assert_eq!(
            icons(recipe_outputs(&plan, frame)),
            [(Icon::Part(main::MODULAR_FRAME), Some(2.0))]
        );
        assert_eq!(recipe_machine(frame), Icon::Machine(main::ASSEMBLER));
        let ore = &plan.recipes[&main::MINE_IRON_ORE];
        assert_eq!(icons(recipe_inputs(&plan, ore)), cross());
    }

    #[test]
    fn byproduct_icons_follow_the_product() {
        let plan = byproduct::plan();
        let plastic = &plan.recipes[&byproduct::MAKE_PLASTIC];
        assert_eq!(
            icons(recipe_outputs(&plan, plastic)),
            [
                (Icon::Part(byproduct::PLASTIC), Some(20.0)),
                (Icon::Part(byproduct::GAS), Some(5.0)),
                (Icon::Part(byproduct::RESIDUE), Some(10.0)),
            ]
        );
    }

    #[test]
    fn recipe_icons_without_parts() {
        let plan = special_outputs::plan();
        assert_eq!(
            icons(recipe_outputs(
                &plan,
                &plan.recipes[&special_outputs::SINK_CONCRETE]
            )),
            [(Icon::Special(SpecialOutput::Coupons), None)]
        );
        let plan = half_filled::plan();
        for id in [half_filled::EMPTY_RECIPE, half_filled::NO_PRODUCT_PART] {
            let recipe = &plan.recipes[&id];
            assert_eq!(icons(recipe_inputs(&plan, recipe)), cross());
            assert_eq!(icons(recipe_outputs(&plan, recipe)), cross());
            assert_eq!(recipe_machine(recipe), Icon::Cross);
        }
    }

    #[test]
    fn facility_icons() {
        let plan = main::plan();
        for (facility, inputs, outputs) in [
            (main::IRON_MINE, vec![], vec![(main::IRON_ORE, 195.0)]),
            (
                main::SMELTERY,
                vec![(main::IRON_ORE, 195.0)],
                // To two facilities.
                vec![(main::IRON_INGOT, 195.0)],
            ),
            (
                main::FRAME_WORKS,
                // The missing plates are added to those that arrive.
                vec![(main::IRON_ROD, 105.0), (main::IRON_PLATE, 90.0)],
                vec![(main::MODULAR_FRAME, 10.0)],
            ),
            (
                main::DEPOT,
                vec![(main::MODULAR_FRAME, 8.0)],
                vec![(main::MODULAR_FRAME, 8.0)],
            ),
        ] {
            let parts = |rates: Vec<(PartId, f64)>| -> Vec<_> {
                rates
                    .into_iter()
                    .map(|(part, rate)| (Icon::Part(part), Some(rate)))
                    .collect()
            };
            assert_eq!(icons(inputs_of(&plan, facility)), parts(inputs));
            assert_eq!(icons(outputs_of(&plan, facility)), parts(outputs));
        }
    }

    #[test]
    fn facility_special_output_icons() {
        use SpecialOutput::{Coupons, Power, Transport};
        let plan = special_outputs::plan();
        assert_eq!(
            icons(outputs_of(&plan, special_outputs::HUB)),
            [Transport, Coupons, Power].map(|special| (Icon::Special(special), None))
        );
        // Beside a part, only power is shown.
        assert_eq!(
            icons(outputs_of(&plan, special_outputs::CONCRETE_WORKS)),
            [
                (Icon::Part(special_outputs::CONCRETE), Some(30.0)),
                (Icon::Special(Power), None),
            ]
        );
    }

    #[test]
    fn half_filled_transfers_add_no_icon() {
        let mut plan = half_filled::plan();
        assert_eq!(inputs_of(&plan, half_filled::WORKSHOP), []);
        // 25 excess. The 15 going nowhere are not added.
        assert_eq!(
            icons(outputs_of(&plan, half_filled::WORKSHOP)),
            [(Icon::Part(half_filled::WIRE), Some(25.0))]
        );
        assert_eq!(icons(outputs_of(&plan, half_filled::OTHER)), cross());

        // Without the recipe, 5 more leave than arrive.
        plan.facilities
            .get_mut(&half_filled::WORKSHOP)
            .unwrap()
            .processes
            .clear();
        assert_eq!(
            icons(inputs_of(&plan, half_filled::WORKSHOP)),
            [(Icon::Part(half_filled::WIRE), Some(5.0))]
        );
    }
}
