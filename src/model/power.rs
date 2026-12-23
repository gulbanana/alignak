//! Power, in megawatts. Consumption is positive and generation negative, except in [`Statistics`].

use super::query::category_key;
use super::*;

const OVERCLOCK_EXPONENT: f64 = 1.321928;
const AMPLIFIED_POWER: f64 = 4.0;
const BOOST_PER_AUGMENTER: f64 = 0.1;

pub fn process_power(plan: &Plan, process: &Process) -> f64 {
    let Some(machine) = plan.machine_of(process) else {
        return 0.0;
    };
    let megawatts = f64::from(machine.megawatts);
    let at = |clock: f64| {
        if megawatts >= 0.0 {
            megawatts * clock.powf(OVERCLOCK_EXPONENT)
        } else {
            megawatts * clock
        }
    };

    let whole = process.machines.floor();
    let fraction = process.machines.fract();
    let shards = f64::from(process.shards);
    let total = if process.machines <= 0.0 {
        0.0
    } else if whole == 0.0 {
        at(fraction + 0.5 * shards)
    } else {
        // Dealing the shards in turn leaves some machines with one more than the others.
        let each = (shards / whole).floor();
        let with_extra = shards % whole;
        with_extra * at(1.0 + 0.5 * (each + 1.0))
            + (whole - with_extra) * at(1.0 + 0.5 * each)
            + at(fraction)
    };
    to_tenth(if process.amplified {
        total * AMPLIFIED_POWER
    } else {
        total
    })
}

pub fn facility_power(plan: &Plan, facility: FacilityId) -> f64 {
    // Rounded again so that processes that cancel out come to exactly 0.
    to_tenth(
        plan.processes(facility)
            .map(|process| process_power(plan, process))
            .sum(),
    )
}

pub(super) fn to_tenth(megawatts: f64) -> f64 {
    (megawatts * 10.0).round_ties_even() / 10.0
}

/// The whole plan's power. All amounts are positive except `net`.
#[derive(Clone, Debug, PartialEq)]
pub struct Statistics<'a> {
    /// By facility category, sorted. Only facilities that generate more than they use.
    pub generation: Vec<(&'a str, f64)>,
    pub total_generation: f64,
    /// By facility category, sorted. Only facilities that use more than they generate.
    pub consumption: Vec<(&'a str, f64)>,
    pub total_consumption: f64,
    /// What the augmenters add, if there are any augmenters.
    pub boost: Option<f64>,
    /// Positive for a surplus.
    pub net: f64,
}

pub fn statistics(plan: &Plan) -> Statistics<'_> {
    let mut generation = BTreeMap::new();
    let mut consumption = BTreeMap::new();
    for (&id, facility) in &plan.facilities {
        let power = facility_power(plan, id);
        let lines = if power < 0.0 {
            &mut generation
        } else if power > 0.0 {
            &mut consumption
        } else {
            continue;
        };
        *lines.entry(category_key(&facility.category)).or_insert(0.0) += power.abs();
    }
    let total_generation: f64 = generation.values().sum();
    let total_consumption: f64 = consumption.values().sum();

    let boost = (plan.augmenters > 0).then(|| {
        let generated: f64 = plan
            .facilities
            .values()
            .flat_map(|facility| facility.processes.values())
            .map(|process| (-process_power(plan, process)).max(0.0))
            .sum();
        generated * f64::from(plan.augmenters) * BOOST_PER_AUGMENTER
    });

    Statistics {
        net: total_generation + boost.unwrap_or(0.0) - total_consumption,
        generation: lines(generation),
        total_generation,
        consumption: lines(consumption),
        total_consumption,
        boost,
    }
}

fn lines(by_category: BTreeMap<(String, &str), f64>) -> Vec<(&str, f64)> {
    by_category
        .into_iter()
        .map(|((_, category), power)| (category, power))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::edit::{Edit, MachineEdit, ProcessEdit};
    use super::*;
    use crate::fixtures::{amplified, generator, main, process};

    #[test]
    fn power_table() {
        for (megawatts, machines, shards, amplified, expected) in [
            (4, 4.5, 0, false, 17.6),
            (4, 1.0, 1, false, 6.8),
            (4, 1.0, 3, false, 13.4),
            (15, 3.0, 4, false, 88.8),
            (4, 0.5, 1, false, 4.0),
            (4, 1.0, 0, true, 16.0),
            (-75, 1.0, 1, false, -112.5),
            (-75, 2.5, 0, false, -187.5),
            (4, 0.0, 2, false, 0.0),
        ] {
            let mut plan = main::plan();
            plan.machines.get_mut(&main::MINER).unwrap().megawatts = megawatts;
            let process = Process {
                recipe: Some(main::MINE_IRON_ORE),
                machines,
                shards,
                amplified,
            };
            assert_eq!(process_power(&plan, &process), expected, "{process:?}");
        }
    }

    #[test]
    fn main_fixture_power() {
        let plan = main::plan();
        for (facility, expected) in [
            (main::IRON_MINE, 15.8),
            (main::SMELTERY, 25.6),
            (main::PLATE_MILL, 12.0),
            (main::ROD_MILL, 28.0),
            (main::FRAME_WORKS, 137.6),
            (main::DEPOT, 0.0),
        ] {
            assert_eq!(facility_power(&plan, facility), expected);
        }
    }

    #[test]
    fn amplified_power_includes_shards() {
        // 4 x (4 x 1.5 ^ 1.321928 + 4) = 43.35
        let plan = amplified::plan();
        assert_eq!(facility_power(&plan, amplified::FOUNDRY), 43.3);
    }

    #[test]
    fn a_process_without_a_machine_uses_nothing() {
        let mut plan = main::plan();
        let mut process = Process {
            machines: 3.0,
            ..Process::default()
        };
        assert_eq!(process_power(&plan, &process), 0.0);
        process.recipe = Some(main::MAKE_SCREWS);
        plan.recipes.get_mut(&main::MAKE_SCREWS).unwrap().machine = None;
        assert_eq!(process_power(&plan, &process), 0.0);
    }

    #[test]
    fn statistics_of_an_empty_plan() {
        assert_eq!(
            statistics(&Plan::default()),
            Statistics {
                generation: vec![],
                total_generation: 0.0,
                consumption: vec![],
                total_consumption: 0.0,
                boost: None,
                net: 0.0,
            }
        );
    }

    #[test]
    fn consumption_only_is_sorted_and_leaves_out_unpowered_facilities() {
        let plan = main::plan();
        let statistics = statistics(&plan);
        assert_eq!(statistics.generation, []);
        assert_eq!(statistics.boost, None);
        let names: Vec<_> = statistics.consumption.iter().map(|line| line.0).collect();
        assert_eq!(names, ["Assembly", "Basic parts", "Raw materials"]);
        for (line, expected) in statistics.consumption.iter().zip([137.6, 40.0, 41.4]) {
            assert!((line.1 - expected).abs() < 1e-9);
        }
        assert!((statistics.net + 219.0).abs() < 1e-9);
    }

    #[test]
    fn a_category_can_both_generate_and_consume() {
        let mut plan = generator::plan();
        assert_eq!(
            statistics(&plan),
            Statistics {
                generation: vec![("Power", 187.5)],
                total_generation: 187.5,
                consumption: vec![("Power", 25.0)],
                total_consumption: 25.0,
                boost: None,
                net: 162.5,
            }
        );

        // The boost counts the generator inside the pump house as well.
        plan.augmenters = 2;
        let boosted = statistics(&plan);
        assert_eq!(boosted.boost, Some(52.5));
        assert_eq!(boosted.net, 215.0);
    }

    #[test]
    fn augmenters_without_generation_add_nothing() {
        let mut plan = main::plan();
        plan.augmenters = 3;
        assert_eq!(statistics(&plan).boost, Some(0.0));
    }

    #[test]
    fn processes_that_cancel_out_count_as_no_power() {
        // 0.1, 0.2 and -0.3 MW, which don't add up to 0 in floating point.
        let mut plan = main::plan();
        let works = main::FRAME_WORKS;
        for (n, recipe, machines) in [
            (0, main::MAKE_SCREWS, 0.06),
            (1, main::MAKE_SCREWS, 0.1),
            (2, main::MAKE_MODULAR_FRAME, 0.1),
        ] {
            for edit in [ProcessEdit::Recipe(recipe), ProcessEdit::Machines(machines)] {
                plan.apply(Edit::Process(works, process(works, n), edit))
                    .unwrap();
            }
        }
        plan.apply(Edit::Machine(main::ASSEMBLER, MachineEdit::Megawatts(-3)))
            .unwrap();
        let powers = plan.processes(works).map(|run| process_power(&plan, run));
        assert!(powers.eq([0.1, 0.2, -0.3]));

        assert_eq!(facility_power(&plan, works), 0.0);
        let statistics = statistics(&plan);
        assert_eq!(statistics.generation, []);
        assert!(
            !statistics
                .consumption
                .iter()
                .any(|line| line.0 == "Assembly")
        );
    }
}
