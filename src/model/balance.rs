//! What a facility is short of, what it has left over, and how many machines it needs.

use super::*;

/// Smaller amounts count as zero. They would display as 0, and are usually rounding error.
const NEGLIGIBLE: f64 = 0.0005;

/// An amount per minute for each part, in the order the parts were first added.
#[derive(Debug, Default)]
pub(super) struct Rates(pub Vec<(PartId, f64)>);

impl Rates {
    pub fn add(&mut self, part: PartId, rate: f64) {
        match self.0.iter_mut().find(|(id, _)| *id == part) {
            Some((_, total)) => *total += rate,
            None => self.0.push((part, rate)),
        }
    }
}

/// Amounts per minute, all positive, in the order the parts are first met.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Balance {
    pub missing: Vec<(PartId, f64)>,
    pub excess: Vec<(PartId, f64)>,
}

pub fn balance(plan: &Plan, facility: FacilityId) -> Balance {
    let mut net = Rates::default();
    for (_, transfer) in plan.inputs(facility) {
        if let Some(part) = transfer.part {
            net.add(part, transfer.rate);
        }
    }
    for (_, transfer) in plan.outputs(facility) {
        if let Some(part) = transfer.part {
            net.add(part, -transfer.rate);
        }
    }
    for process in plan.processes(facility) {
        for (part, rate) in process_rates(plan, process) {
            net.add(part, rate);
        }
    }

    let mut balance = Balance::default();
    for (part, rate) in net.0 {
        if rate <= -NEGLIGIBLE {
            balance.missing.push((part, -rate));
        } else if rate >= NEGLIGIBLE {
            balance.excess.push((part, rate));
        }
    }
    balance
}

/// What a process makes, and what it uses as negative amounts. Per minute.
pub(super) fn process_rates(plan: &Plan, process: &Process) -> impl Iterator<Item = (PartId, f64)> {
    let output = if process.amplified { 2.0 } else { 1.0 };
    let runs = process.runs();
    let items = plan
        .recipe_of(process)
        .into_iter()
        .flat_map(|recipe| recipe.items.values());
    items.filter_map(move |item| {
        let factor = match item.role {
            Role::Ingredient => -1.0,
            Role::Product | Role::Byproduct => output,
        };
        Some((item.part?, factor * item.rate * runs))
    })
}

/// How many of each kind of machine to build, by heading, in the order they are first met. Each
/// process is rounded up to whole machines.
pub fn machine_counts(plan: &Plan, facility: FacilityId) -> Vec<(&str, u64)> {
    let mut counts: Vec<(&str, u64)> = Vec::new();
    for process in plan.processes(facility) {
        let Some(machine) = plan.machine_of(process) else {
            continue;
        };
        let count = process.whole_machines();
        match counts
            .iter_mut()
            .find(|(title, _)| *title == machine.plural())
        {
            Some((_, total)) => *total = total.saturating_add(count),
            None => counts.push((machine.plural(), count)),
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::edit::{Edit, ItemEdit, TransferEdit};
    use super::*;
    use crate::fixtures::{amplified, byproduct, generator, half_filled, item, main, process};

    fn balanced(plan: &Plan, facility: FacilityId) -> bool {
        balance(plan, facility) == Balance::default()
    }

    #[test]
    fn main_fixture() {
        let plan = main::plan();
        for facility in [
            main::IRON_MINE,
            main::SMELTERY,
            main::PLATE_MILL,
            main::ROD_MILL,
        ] {
            assert!(balanced(&plan, facility), "{facility:?}");
        }
        assert_eq!(
            balance(&plan, main::FRAME_WORKS),
            Balance {
                missing: vec![(main::IRON_PLATE, 30.0)],
                excess: vec![(main::MODULAR_FRAME, 2.0)],
            }
        );
        assert_eq!(
            balance(&plan, main::DEPOT),
            Balance {
                missing: vec![],
                excess: vec![(main::MODULAR_FRAME, 8.0)],
            }
        );
    }

    #[test]
    fn main_fixture_machines() {
        let plan = main::plan();
        assert_eq!(
            machine_counts(&plan, main::FRAME_WORKS),
            [("Assemblers", 8), ("Constructors", 5)]
        );
        assert_eq!(machine_counts(&plan, main::IRON_MINE), [("Miners", 4)]);
        assert_eq!(machine_counts(&plan, main::DEPOT), []);
    }

    #[test]
    fn machines_round_up_per_process_and_fall_back_to_the_name() {
        let mut plan = main::plan();
        let works = plan.facilities.get_mut(&main::FRAME_WORKS).unwrap();
        for process in works.processes.values_mut() {
            process.recipe = Some(main::MAKE_SCREWS);
            process.machines = 1.2;
        }
        plan.machines
            .get_mut(&main::CONSTRUCTOR)
            .unwrap()
            .plural
            .clear();
        assert_eq!(
            machine_counts(&plan, main::FRAME_WORKS),
            [("Constructor", 6)]
        );
    }

    #[test]
    fn amplifying_doubles_output_only() {
        // Two machines and a shard run 2.5 times.
        assert_eq!(
            balance(&amplified::plan(), amplified::FOUNDRY),
            Balance {
                missing: vec![(amplified::COPPER_ORE, 75.0)],
                excess: vec![(amplified::COPPER_INGOT, 150.0)],
            }
        );
    }

    #[test]
    fn byproducts_are_produced() {
        assert_eq!(
            balance(&byproduct::plan(), byproduct::OIL_WORKS),
            Balance {
                missing: vec![(byproduct::CRUDE_OIL, 60.0)],
                excess: vec![(byproduct::RESIDUE, 20.0), (byproduct::GAS, 10.0)],
            }
        );
    }

    #[test]
    fn half_filled_rows_count_as_far_as_they_can() {
        // 10 in, 15 out and 30 made. The row without a part is skipped.
        assert_eq!(
            balance(&half_filled::plan(), half_filled::WORKSHOP),
            Balance {
                missing: vec![],
                excess: vec![(half_filled::WIRE, 25.0)],
            }
        );
        assert_eq!(
            machine_counts(&half_filled::plan(), half_filled::WORKSHOP),
            []
        );
    }

    #[test]
    fn listed_in_the_order_met() {
        // Water arrives by transfer, so it comes before coal, which only the recipe mentions.
        let mut plan = generator::plan();
        set_rate(&mut plan, generator::WATER_TO_POWER_PLANT, 100.0);
        assert_eq!(
            balance(&plan, generator::POWER_PLANT).missing,
            [(generator::WATER, 12.5), (generator::COAL, 37.5)]
        );
    }

    fn set_rate(plan: &mut Plan, id: TransferId, rate: f64) {
        let edit = Edit::Transfer(id, TransferEdit::Rate(rate));
        plan.apply(edit).unwrap();
    }

    #[test]
    fn rounding_error_is_not_an_imbalance() {
        let mut plan = main::plan();
        let mill = main::ROD_MILL;
        let runs = |machines| Process {
            recipe: Some(main::MAKE_IRON_ROD),
            machines,
            ..Process::default()
        };
        plan.facilities.get_mut(&mill).unwrap().processes =
            [(process(mill, 0), runs(0.1)), (process(mill, 1), runs(0.2))].into();
        for tenths in 1..2000 {
            let rate = f64::from(tenths) / 10.0;
            for n in [0, 1] {
                let id = item(main::MAKE_IRON_ROD, n);
                plan.apply(Edit::Item(main::MAKE_IRON_ROD, id, ItemEdit::Rate(rate)))
                    .unwrap();
            }
            // What the user would type: 0.3 of the rate, to two decimal places.
            let total = f64::from(tenths * 3) / 100.0;
            set_rate(&mut plan, main::INGOTS_TO_ROD_MILL, total);
            set_rate(&mut plan, main::RODS_TO_FRAME_WORKS, total);
            assert!(balanced(&plan, mill), "{rate}");
        }
    }

    #[test]
    fn the_smallest_visible_amount_is_reported() {
        let mut plan = main::plan();
        set_rate(&mut plan, main::RODS_TO_FRAME_WORKS, 105.0004);
        assert!(balanced(&plan, main::ROD_MILL));
        set_rate(&mut plan, main::RODS_TO_FRAME_WORKS, 105.001);
        assert_eq!(balance(&plan, main::ROD_MILL).missing.len(), 1);
        set_rate(&mut plan, main::RODS_TO_FRAME_WORKS, 104.999);
        assert_eq!(balance(&plan, main::ROD_MILL).excess.len(), 1);
    }
}
