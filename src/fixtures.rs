//! Sample plans with fixed IDs, for scenes and tests.
//!
//! Each module is one plan, with constants for its records. Items and processes have no constants:
//! use [`item`] and [`process`], which count from 0 in the order the records appear.

use uuid::Uuid;

#[cfg(test)]
use crate::model::edit::*;
use crate::model::*;

/// The nth item of a recipe, counting ingredients, then the product, then byproducts.
pub const fn item(recipe: RecipeId, n: u128) -> ItemId {
    ItemId(Uuid::from_u128(recipe.0.as_u128() * 0x100 + n))
}

/// The nth process of a facility.
pub const fn process(facility: FacilityId, n: u128) -> ProcessId {
    ProcessId(Uuid::from_u128(facility.0.as_u128() * 0x100 + n))
}

const fn part_id(n: u128) -> PartId {
    PartId(Uuid::from_u128(0x1000 + n))
}

const fn machine_id(n: u128) -> MachineId {
    MachineId(Uuid::from_u128(0x2000 + n))
}

const fn recipe_id(n: u128) -> RecipeId {
    RecipeId(Uuid::from_u128(0x3000 + n))
}

const fn facility_id(n: u128) -> FacilityId {
    FacilityId(Uuid::from_u128(0x4000 + n))
}

const fn transfer_id(n: u128) -> TransferId {
    TransferId(Uuid::from_u128(0x5000 + n))
}

/// Every fixture, with a name for scenes and test failures.
pub fn all() -> [(&'static str, Plan); 7] {
    [
        ("main", main::plan()),
        ("generator", generator::plan()),
        ("amplified", amplified::plan()),
        ("alternates", alternates::plan()),
        ("byproduct", byproduct::plan()),
        ("special_outputs", special_outputs::plan()),
        ("half_filled", half_filled::plan()),
    ]
}

/// The plan drawn in `docs/reference/facilities-*.png`.
pub mod main {
    use super::*;

    pub const IRON_ORE: PartId = part_id(1);
    pub const IRON_INGOT: PartId = part_id(2);
    pub const IRON_PLATE: PartId = part_id(3);
    pub const IRON_ROD: PartId = part_id(4);
    pub const SCREWS: PartId = part_id(5);
    pub const REINFORCED_IRON_PLATE: PartId = part_id(6);
    pub const MODULAR_FRAME: PartId = part_id(7);

    pub const MINER: MachineId = machine_id(1);
    pub const SMELTER: MachineId = machine_id(2);
    pub const CONSTRUCTOR: MachineId = machine_id(3);
    pub const ASSEMBLER: MachineId = machine_id(4);

    pub const MINE_IRON_ORE: RecipeId = recipe_id(1);
    pub const MAKE_IRON_INGOT: RecipeId = recipe_id(2);
    pub const MAKE_IRON_PLATE: RecipeId = recipe_id(3);
    pub const MAKE_IRON_ROD: RecipeId = recipe_id(4);
    pub const MAKE_SCREWS: RecipeId = recipe_id(5);
    pub const CAST_SCREWS: RecipeId = recipe_id(6);
    pub const MAKE_REINFORCED_IRON_PLATE: RecipeId = recipe_id(7);
    pub const BOLTED_IRON_PLATE: RecipeId = recipe_id(8);
    pub const MAKE_MODULAR_FRAME: RecipeId = recipe_id(9);
    pub const BOLTED_FRAME: RecipeId = recipe_id(10);

    pub const IRON_MINE: FacilityId = facility_id(1);
    pub const SMELTERY: FacilityId = facility_id(2);
    pub const PLATE_MILL: FacilityId = facility_id(3);
    pub const ROD_MILL: FacilityId = facility_id(4);
    pub const FRAME_WORKS: FacilityId = facility_id(5);
    pub const DEPOT: FacilityId = facility_id(6);

    pub const ORE_TO_SMELTERY: TransferId = transfer_id(1);
    pub const INGOTS_TO_PLATE_MILL: TransferId = transfer_id(2);
    pub const INGOTS_TO_ROD_MILL: TransferId = transfer_id(3);
    pub const RODS_TO_FRAME_WORKS: TransferId = transfer_id(4);
    pub const PLATES_TO_FRAME_WORKS: TransferId = transfer_id(5);
    pub const FRAMES_TO_DEPOT: TransferId = transfer_id(6);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, IRON_ORE, "Iron Ore", "Raw Resources");
        add_part(&mut plan, IRON_INGOT, "Iron Ingot", "Ingots");
        for (id, name) in [
            (IRON_PLATE, "Iron Plate"),
            (IRON_ROD, "Iron Rod"),
            (SCREWS, "Screws"),
            (REINFORCED_IRON_PLATE, "Reinforced Iron Plate"),
            (MODULAR_FRAME, "Modular Frame"),
        ] {
            add_part(&mut plan, id, name, "Standard Parts");
        }

        add_machine(&mut plan, MINER, "Miner", 5);
        add_machine(&mut plan, SMELTER, "Smelter", 4);
        add_machine(&mut plan, CONSTRUCTOR, "Constructor", 4);
        add_machine(&mut plan, ASSEMBLER, "Assembler", 15);

        add_recipe(
            &mut plan,
            (MINE_IRON_ORE, "Iron Ore", MINER),
            &[],
            &[(IRON_ORE, 60.0)],
        );
        add_recipe(
            &mut plan,
            (MAKE_IRON_INGOT, "Iron Ingot", SMELTER),
            &[(IRON_ORE, 30.0)],
            &[(IRON_INGOT, 30.0)],
        );
        add_recipe(
            &mut plan,
            (MAKE_IRON_PLATE, "Iron Plate", CONSTRUCTOR),
            &[(IRON_INGOT, 30.0)],
            &[(IRON_PLATE, 20.0)],
        );
        add_recipe(
            &mut plan,
            (MAKE_IRON_ROD, "Iron Rod", CONSTRUCTOR),
            &[(IRON_INGOT, 15.0)],
            &[(IRON_ROD, 15.0)],
        );
        add_recipe(
            &mut plan,
            (MAKE_SCREWS, "Screws", CONSTRUCTOR),
            &[(IRON_ROD, 10.0)],
            &[(SCREWS, 40.0)],
        );
        add_recipe(
            &mut plan,
            (CAST_SCREWS, "Cast Screws", CONSTRUCTOR),
            &[(IRON_INGOT, 12.5)],
            &[(SCREWS, 50.0)],
        );
        add_recipe(
            &mut plan,
            (
                MAKE_REINFORCED_IRON_PLATE,
                "Reinforced Iron Plate",
                ASSEMBLER,
            ),
            &[(IRON_PLATE, 30.0), (SCREWS, 60.0)],
            &[(REINFORCED_IRON_PLATE, 5.0)],
        );
        add_recipe(
            &mut plan,
            (BOLTED_IRON_PLATE, "Bolted Iron Plate", ASSEMBLER),
            &[(IRON_PLATE, 90.0), (SCREWS, 250.0)],
            &[(REINFORCED_IRON_PLATE, 15.0)],
        );
        add_recipe(
            &mut plan,
            (MAKE_MODULAR_FRAME, "Modular Frame", ASSEMBLER),
            &[(REINFORCED_IRON_PLATE, 3.0), (IRON_ROD, 12.0)],
            &[(MODULAR_FRAME, 2.0)],
        );
        add_recipe(
            &mut plan,
            (BOLTED_FRAME, "Bolted Frame", ASSEMBLER),
            &[(REINFORCED_IRON_PLATE, 7.5), (SCREWS, 140.0)],
            &[(MODULAR_FRAME, 5.0)],
        );

        add_facility(
            &mut plan,
            (IRON_MINE, "Iron Mine", "Raw materials"),
            &[(MINE_IRON_ORE, 3.25)],
        );
        add_facility(
            &mut plan,
            (SMELTERY, "Smelter", "Raw materials"),
            &[(MAKE_IRON_INGOT, 6.5)],
        );
        add_facility(
            &mut plan,
            (PLATE_MILL, "Plate Mill", "Basic parts"),
            &[(MAKE_IRON_PLATE, 3.0)],
        );
        add_facility(
            &mut plan,
            (ROD_MILL, "Rod Mill", "Basic parts"),
            &[(MAKE_IRON_ROD, 7.0)],
        );
        add_facility(
            &mut plan,
            (FRAME_WORKS, "Frame Works", "Assembly"),
            &[
                (MAKE_MODULAR_FRAME, 5.0),
                (MAKE_REINFORCED_IRON_PLATE, 3.0),
                (MAKE_SCREWS, 4.5),
            ],
        );
        plan.facilities.get_mut(&FRAME_WORKS).unwrap().notes = "grid B4, by the lake".into();
        add_facility(&mut plan, (DEPOT, "Depot", "Storage"), &[]);

        for (id, part, rate, from, to) in [
            (ORE_TO_SMELTERY, IRON_ORE, 195.0, IRON_MINE, SMELTERY),
            (INGOTS_TO_PLATE_MILL, IRON_INGOT, 90.0, SMELTERY, PLATE_MILL),
            (INGOTS_TO_ROD_MILL, IRON_INGOT, 105.0, SMELTERY, ROD_MILL),
            (RODS_TO_FRAME_WORKS, IRON_ROD, 105.0, ROD_MILL, FRAME_WORKS),
            (
                PLATES_TO_FRAME_WORKS,
                IRON_PLATE,
                60.0,
                PLATE_MILL,
                FRAME_WORKS,
            ),
            (FRAMES_TO_DEPOT, MODULAR_FRAME, 8.0, FRAME_WORKS, DEPOT),
        ] {
            add_transfer(&mut plan, id, part, rate, (from, to));
        }
        plan
    }
}

/// A net generator, and a net consumer in the same category that also generates.
pub mod generator {
    use super::*;

    pub const COAL: PartId = part_id(1);
    pub const WATER: PartId = part_id(2);
    pub const COAL_GENERATOR: MachineId = machine_id(1);
    pub const WATER_EXTRACTOR: MachineId = machine_id(2);
    pub const BURN_COAL: RecipeId = recipe_id(1);
    pub const EXTRACT_WATER: RecipeId = recipe_id(2);
    /// 187.5 MW generated.
    pub const POWER_PLANT: FacilityId = facility_id(1);
    /// 100 MW used and 75 MW generated.
    pub const PUMP_HOUSE: FacilityId = facility_id(2);
    pub const WATER_TO_POWER_PLANT: TransferId = transfer_id(1);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, COAL, "Coal", "Raw Resources");
        add_part(&mut plan, WATER, "Water", "Fluids");
        add_machine(&mut plan, COAL_GENERATOR, "Coal Generator", -75);
        set_special_output(&mut plan, COAL_GENERATOR, SpecialOutput::Power);
        add_machine(&mut plan, WATER_EXTRACTOR, "Water Extractor", 20);
        add_recipe(
            &mut plan,
            (BURN_COAL, "Coal Power", COAL_GENERATOR),
            &[(COAL, 15.0), (WATER, 45.0)],
            &[],
        );
        add_recipe(
            &mut plan,
            (EXTRACT_WATER, "Water", WATER_EXTRACTOR),
            &[],
            &[(WATER, 120.0)],
        );
        add_facility(
            &mut plan,
            (POWER_PLANT, "Power Plant", "Power"),
            &[(BURN_COAL, 2.5)],
        );
        add_facility(
            &mut plan,
            (PUMP_HOUSE, "Pump House", "Power"),
            &[(EXTRACT_WATER, 5.0), (BURN_COAL, 1.0)],
        );
        add_transfer(
            &mut plan,
            WATER_TO_POWER_PLANT,
            WATER,
            112.5,
            (PUMP_HOUSE, POWER_PLANT),
        );
        plan
    }
}

/// One amplified process with a power shard.
pub mod amplified {
    use super::*;

    pub const COPPER_ORE: PartId = part_id(1);
    pub const COPPER_INGOT: PartId = part_id(2);
    pub const SMELTER: MachineId = machine_id(1);
    pub const MAKE_COPPER_INGOT: RecipeId = recipe_id(1);
    pub const FOUNDRY: FacilityId = facility_id(1);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, COPPER_ORE, "Copper Ore", "Raw Resources");
        add_part(&mut plan, COPPER_INGOT, "Copper Ingot", "Ingots");
        add_machine(&mut plan, SMELTER, "Smelter", 4);
        add_recipe(
            &mut plan,
            (MAKE_COPPER_INGOT, "Copper Ingot", SMELTER),
            &[(COPPER_ORE, 30.0)],
            &[(COPPER_INGOT, 30.0)],
        );
        add_facility(
            &mut plan,
            (FOUNDRY, "Copper Foundry", "Raw materials"),
            &[(MAKE_COPPER_INGOT, 2.0)],
        );
        let process = plan
            .facilities
            .get_mut(&FOUNDRY)
            .and_then(|facility| facility.processes.get_mut(&process(FOUNDRY, 0)))
            .unwrap();
        process.shards = 1;
        process.amplified = true;
        plan
    }
}

/// Three recipes for one part, with an unrelated one between them.
pub mod alternates {
    use super::*;

    pub const IRON_INGOT: PartId = part_id(1);
    pub const STEEL_BEAM: PartId = part_id(2);
    pub const SCREWS: PartId = part_id(3);
    pub const CONSTRUCTOR: MachineId = machine_id(1);
    pub const CAST_SCREWS: RecipeId = recipe_id(1);
    pub const MAKE_STEEL_BEAM: RecipeId = recipe_id(2);
    pub const STEEL_SCREWS: RecipeId = recipe_id(3);
    pub const BULK_SCREWS: RecipeId = recipe_id(4);
    pub const SCREW_SHOP: FacilityId = facility_id(1);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, IRON_INGOT, "Iron Ingot", "Ingots");
        add_part(&mut plan, STEEL_BEAM, "Steel Beam", "Standard Parts");
        add_part(&mut plan, SCREWS, "Screws", "Standard Parts");
        add_machine(&mut plan, CONSTRUCTOR, "Constructor", 4);
        for (id, name, ingredient, product) in [
            (
                CAST_SCREWS,
                "Cast Screws",
                (IRON_INGOT, 12.5),
                (SCREWS, 50.0),
            ),
            (
                MAKE_STEEL_BEAM,
                "Steel Beam",
                (IRON_INGOT, 60.0),
                (STEEL_BEAM, 15.0),
            ),
            (
                STEEL_SCREWS,
                "Steel Screws",
                (STEEL_BEAM, 5.0),
                (SCREWS, 260.0),
            ),
            (
                BULK_SCREWS,
                "Bulk Screws",
                (IRON_INGOT, 100.0),
                (SCREWS, 390.0),
            ),
        ] {
            add_recipe(
                &mut plan,
                (id, name, CONSTRUCTOR),
                &[ingredient],
                &[product],
            );
        }
        add_facility(
            &mut plan,
            (SCREW_SHOP, "Screw Shop", "Basic parts"),
            &[(STEEL_SCREWS, 1.0)],
        );
        plan
    }
}

/// A recipe with two byproducts, both of which sort before its product.
pub mod byproduct {
    use super::*;

    pub const CRUDE_OIL: PartId = part_id(1);
    pub const PLASTIC: PartId = part_id(2);
    pub const RESIDUE: PartId = part_id(3);
    pub const GAS: PartId = part_id(4);
    pub const REFINERY: MachineId = machine_id(1);
    pub const MAKE_PLASTIC: RecipeId = recipe_id(1);
    pub const OIL_WORKS: FacilityId = facility_id(1);
    pub const PLASTIC_STORE: FacilityId = facility_id(2);
    pub const PLASTIC_TO_STORE: TransferId = transfer_id(1);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, CRUDE_OIL, "Crude Oil", "Fluids");
        add_part(&mut plan, PLASTIC, "Plastic", "Standard Parts");
        add_part(&mut plan, RESIDUE, "Heavy Oil Residue", "Fluids");
        add_part(&mut plan, GAS, "Gas", "Fluids");
        add_machine(&mut plan, REFINERY, "Refinery", 30);
        plan.machines.get_mut(&REFINERY).unwrap().plural = "Refineries".into();
        add_recipe(
            &mut plan,
            (MAKE_PLASTIC, "Plastic", REFINERY),
            &[(CRUDE_OIL, 30.0)],
            &[(PLASTIC, 20.0), (RESIDUE, 10.0), (GAS, 5.0)],
        );
        add_facility(
            &mut plan,
            (OIL_WORKS, "Oil Works", "Oil"),
            &[(MAKE_PLASTIC, 2.0)],
        );
        add_facility(&mut plan, (PLASTIC_STORE, "Plastic Store", "Storage"), &[]);
        add_transfer(
            &mut plan,
            PLASTIC_TO_STORE,
            PLASTIC,
            40.0,
            (OIL_WORKS, PLASTIC_STORE),
        );
        plan
    }
}

/// Machines that make power, transport and coupons, alone and beside a part.
pub mod special_outputs {
    use super::*;

    pub const CONCRETE: PartId = part_id(1);
    pub const TRAIN_STATION: MachineId = machine_id(1);
    pub const SINK: MachineId = machine_id(2);
    pub const GEOTHERMAL: MachineId = machine_id(3);
    pub const CONSTRUCTOR: MachineId = machine_id(4);
    pub const RUN_TRAINS: RecipeId = recipe_id(1);
    pub const SINK_CONCRETE: RecipeId = recipe_id(2);
    pub const GEOTHERMAL_POWER: RecipeId = recipe_id(3);
    pub const MAKE_CONCRETE: RecipeId = recipe_id(4);
    /// Trains, coupons and power, but no parts.
    pub const HUB: FacilityId = facility_id(1);
    /// The same three, and concrete.
    pub const CONCRETE_WORKS: FacilityId = facility_id(2);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, CONCRETE, "Concrete", "Standard Parts");
        add_machine(&mut plan, TRAIN_STATION, "Train Station", 50);
        set_special_output(&mut plan, TRAIN_STATION, SpecialOutput::Transport);
        add_machine(&mut plan, SINK, "AWESOME Sink", 30);
        set_special_output(&mut plan, SINK, SpecialOutput::Coupons);
        add_machine(&mut plan, GEOTHERMAL, "Geothermal Generator", -200);
        set_special_output(&mut plan, GEOTHERMAL, SpecialOutput::Power);
        add_machine(&mut plan, CONSTRUCTOR, "Constructor", 4);
        add_recipe(&mut plan, (RUN_TRAINS, "Trains", TRAIN_STATION), &[], &[]);
        add_recipe(
            &mut plan,
            (SINK_CONCRETE, "Sink Concrete", SINK),
            &[(CONCRETE, 60.0)],
            &[],
        );
        add_recipe(
            &mut plan,
            (GEOTHERMAL_POWER, "Geothermal Power", GEOTHERMAL),
            &[],
            &[],
        );
        add_recipe(
            &mut plan,
            (MAKE_CONCRETE, "Concrete", CONSTRUCTOR),
            &[],
            &[(CONCRETE, 15.0)],
        );
        let specials = [
            (RUN_TRAINS, 2.0),
            (SINK_CONCRETE, 1.0),
            (GEOTHERMAL_POWER, 1.0),
        ];
        add_facility(&mut plan, (HUB, "Hub", "Logistics"), &specials);
        add_facility(
            &mut plan,
            (CONCRETE_WORKS, "Concrete Works", "Basic parts"),
            &[&specials[..], &[(MAKE_CONCRETE, 6.0)]].concat(),
        );
        plan
    }
}

/// Every kind of reference left empty at least once.
pub mod half_filled {
    use super::*;

    pub const WIRE: PartId = part_id(1);
    /// No machine and an ingredient without a part, but a product.
    pub const NO_MACHINE: RecipeId = recipe_id(1);
    /// A product without a part, and a byproduct with one.
    pub const NO_PRODUCT_PART: RecipeId = recipe_id(2);
    pub const EMPTY_RECIPE: RecipeId = recipe_id(3);
    pub const WORKSHOP: FacilityId = facility_id(1);
    pub const OTHER: FacilityId = facility_id(2);
    pub const INPUT_WITHOUT_SOURCE: TransferId = transfer_id(1);
    pub const INPUT_WITHOUT_PART: TransferId = transfer_id(2);
    pub const OUTPUT_WITHOUT_DESTINATION: TransferId = transfer_id(3);
    pub const EMPTY_OUTPUT: TransferId = transfer_id(4);

    pub fn plan() -> Plan {
        let mut plan = Plan::default();
        add_part(&mut plan, WIRE, "Wire", "Standard Parts");
        let recipe = |name: &str, items: Vec<(ItemId, Item)>| Recipe {
            game_id: None,
            name: name.into(),
            machine: None,
            items: items.into_iter().collect(),
        };
        let row = |part, role, rate| Item { part, role, rate };
        plan.recipes.insert(
            NO_MACHINE,
            recipe(
                "No Machine",
                vec![
                    (item(NO_MACHINE, 0), row(None, Role::Ingredient, 7.0)),
                    (item(NO_MACHINE, 1), row(Some(WIRE), Role::Product, 30.0)),
                ],
            ),
        );
        plan.recipes.insert(
            NO_PRODUCT_PART,
            recipe(
                "No Product Part",
                vec![
                    (item(NO_PRODUCT_PART, 0), row(None, Role::Product, 0.0)),
                    (
                        item(NO_PRODUCT_PART, 1),
                        row(Some(WIRE), Role::Byproduct, 1.0),
                    ),
                ],
            ),
        );
        plan.recipes.insert(EMPTY_RECIPE, Recipe::default());

        add_facility(
            &mut plan,
            (WORKSHOP, "Workshop", "Facilities"),
            &[(NO_MACHINE, 1.0)],
        );
        plan.facilities
            .get_mut(&WORKSHOP)
            .unwrap()
            .processes
            .insert(process(WORKSHOP, 1), Process::default());
        add_facility(&mut plan, (OTHER, "Other", "Facilities"), &[]);

        let ends = |from, to, part, rate| Transfer {
            from,
            to,
            part,
            rate,
        };
        plan.transfers.extend([
            (
                INPUT_WITHOUT_SOURCE,
                ends(None, Some(WORKSHOP), Some(WIRE), 10.0),
            ),
            (
                INPUT_WITHOUT_PART,
                ends(Some(OTHER), Some(WORKSHOP), None, 20.0),
            ),
            (
                OUTPUT_WITHOUT_DESTINATION,
                ends(Some(WORKSHOP), None, Some(WIRE), 15.0),
            ),
            (EMPTY_OUTPUT, ends(Some(WORKSHOP), None, None, 0.0)),
        ]);
        plan
    }
}

fn add_part(plan: &mut Plan, id: PartId, name: &str, category: &str) {
    let part = Part {
        name: name.into(),
        category: category.into(),
        icon: None,
        game_id: None,
    };
    plan.parts.insert(id, part);
}

fn add_machine(plan: &mut Plan, id: MachineId, name: &str, megawatts: i32) {
    let machine = Machine {
        name: name.into(),
        plural: format!("{name}s"),
        megawatts,
        ..Machine::default()
    };
    plan.machines.insert(id, machine);
}

fn set_special_output(plan: &mut Plan, id: MachineId, output: SpecialOutput) {
    plan.machines.get_mut(&id).unwrap().special_output = Some(output);
}

/// The first of `made` is the product and the rest are byproducts.
fn add_recipe(
    plan: &mut Plan,
    (id, name, machine): (RecipeId, &str, MachineId),
    ingredients: &[(PartId, f64)],
    made: &[(PartId, f64)],
) {
    let roles = std::iter::repeat_n(Role::Ingredient, ingredients.len())
        .chain([Role::Product])
        .chain(std::iter::repeat(Role::Byproduct));
    let items = ingredients
        .iter()
        .chain(made)
        .zip(roles)
        .zip(0..)
        .map(|((&(part, rate), role), n)| {
            let part = Some(part);
            (item(id, n), Item { part, role, rate })
        })
        .collect();
    let recipe = Recipe {
        name: name.into(),
        machine: Some(machine),
        items,
        game_id: None,
    };
    plan.recipes.insert(id, recipe);
}

fn add_facility(
    plan: &mut Plan,
    (id, name, category): (FacilityId, &str, &str),
    runs: &[(RecipeId, f64)],
) {
    let processes = runs
        .iter()
        .zip(0..)
        .map(|(&(recipe, machines), n)| {
            let run = Process {
                recipe: Some(recipe),
                machines,
                ..Process::default()
            };
            (process(id, n), run)
        })
        .collect();
    let facility = Facility {
        name: name.into(),
        category: category.into(),
        notes: String::new(),
        processes,
    };
    plan.facilities.insert(id, facility);
}

fn add_transfer(
    plan: &mut Plan,
    id: TransferId,
    part: PartId,
    rate: f64,
    (from, to): (FacilityId, FacilityId),
) {
    let transfer = Transfer {
        from: Some(from),
        to: Some(to),
        part: Some(part),
        rate,
    };
    plan.transfers.insert(id, transfer);
}

/// Edits that can be applied to the plan one after another, covering every kind and ending with
/// every record deleted.
#[cfg(test)]
pub fn every_edit(plan: &Plan) -> Vec<Edit> {
    use Edit::*;

    let part = part_id(0x900);
    let machine = machine_id(0x900);
    let (recipe, alternate) = (recipe_id(0x900), recipe_id(0x901));
    let (facility, other) = (facility_id(0x900), facility_id(0x901));
    let (input, output) = (transfer_id(0x900), transfer_id(0x901));
    let run = process(facility, 0);
    let mut edits = vec![
        AddPart(part),
        AddMachine(machine),
        AddRecipe(recipe),
        AddIngredient(recipe, item(recipe, 0)),
        AddProduct(recipe, item(recipe, 1)),
        AddProduct(recipe, item(recipe, 2)),
        AddProduct(recipe, item(recipe, 3)),
        AddFacility(facility),
        AddFacility(other),
        AddProcess(facility, run),
        AddInput(facility, input),
        AddOutput(facility, output),
        Augmenters(3),
    ];

    // Point everything that exists at the new records, so that deleting them reaches far.
    let mut items = vec![(recipe, item(recipe, 0)), (recipe, item(recipe, 1))];
    let mut processes = vec![(facility, run)];
    let mut transfers = vec![input, output];
    for (&id, recipe) in &plan.recipes {
        edits.push(Recipe(id, RecipeEdit::Machine(machine)));
        items.extend(recipe.items.keys().map(|&item| (id, item)));
    }
    for (&id, facility) in &plan.facilities {
        processes.extend(facility.processes.keys().map(|&process| (id, process)));
    }
    transfers.extend(plan.transfers.keys());
    for (recipe, id) in items {
        edits.push(Item(recipe, id, ItemEdit::Part(part)));
        edits.push(Item(recipe, id, ItemEdit::Rate(12.5)));
    }
    for (facility, id) in processes {
        edits.push(Process(facility, id, ProcessEdit::Recipe(recipe)));
        edits.push(Process(facility, id, ProcessEdit::Machines(2.25)));
        edits.push(Process(facility, id, ProcessEdit::Shards(3)));
        edits.push(Process(facility, id, ProcessEdit::Amplified(true)));
    }
    for id in transfers {
        edits.push(Transfer(id, TransferEdit::Part(part)));
        edits.push(Transfer(id, TransferEdit::Rate(0.1)));
        edits.push(Transfer(id, TransferEdit::From(facility)));
    }
    edits.extend([
        Transfer(input, TransferEdit::To(other)),
        Transfer(output, TransferEdit::To(facility)),
        Part(part, PartEdit::Name("Süßstoff 'x'".into())),
        Part(part, PartEdit::Category("Odds and ends".into())),
        Part(part, PartEdit::Icon([1, 2, 3].into())),
        Part(part, PartEdit::GameId("Desc_X_C".into())),
        Machine(machine, MachineEdit::Name("Press".into())),
        Machine(machine, MachineEdit::Plural("Presses".into())),
        Machine(machine, MachineEdit::Icon([4, 5].into())),
        Machine(machine, MachineEdit::GameId("Build_X_C".into())),
        Machine(machine, MachineEdit::Megawatts(-7)),
    ]);
    for output in [
        SpecialOutput::Power,
        SpecialOutput::Transport,
        SpecialOutput::Coupons,
    ] {
        edits.push(Machine(machine, MachineEdit::SpecialOutput(Some(output))));
    }
    edits.extend([
        Machine(machine, MachineEdit::SpecialOutput(None)),
        Machine(
            machine,
            MachineEdit::SpecialOutput(Some(SpecialOutput::Power)),
        ),
        Recipe(recipe, RecipeEdit::Name("Pressing".into())),
        Recipe(recipe, RecipeEdit::GameId("Recipe_X_C".into())),
        Recipe(recipe, RecipeEdit::Machine(machine)),
        // No change.
        Recipe(recipe, RecipeEdit::Machine(machine)),
        AddAlternate {
            of: recipe,
            id: alternate,
            product: item(alternate, 0),
        },
        Facility(facility, FacilityEdit::Name("Press Shop".into())),
        Facility(facility, FacilityEdit::Category("Workshops".into())),
        Facility(facility, FacilityEdit::Notes("by the cliff".into())),
        // An ingredient, then the product, which promotes a byproduct.
        Delete(Record::Item(recipe, item(recipe, 0))),
        Delete(Record::Item(recipe, item(recipe, 1))),
        Delete(Record::Transfer(output)),
        // Each still in use.
        Delete(Record::Part(part)),
        Delete(Record::Machine(machine)),
        Delete(Record::Recipe(recipe)),
        Delete(Record::Process(facility, run)),
        Delete(Record::Facility(facility)),
        Delete(Record::Recipe(alternate)),
        Delete(Record::Facility(other)),
    ]);
    edits.extend(plan.parts.keys().map(|&id| Delete(Record::Part(id))));
    edits.extend(
        plan.facilities
            .keys()
            .map(|&id| Delete(Record::Facility(id))),
    );
    edits.extend(plan.machines.keys().map(|&id| Delete(Record::Machine(id))));
    edits.extend(plan.recipes.keys().map(|&id| Delete(Record::Recipe(id))));
    edits
}
