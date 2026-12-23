//! The only way to change a plan, and the record of what changed.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::collections::btree_set::{self, BTreeSet};

use super::*;

/// One change the user can make. Adds take the new ID, because making one reads the clock.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    AddPart(PartId),
    AddMachine(MachineId),
    AddRecipe(RecipeId),
    AddFacility(FacilityId),
    AddProcess(FacilityId, ProcessId),
    AddInput(FacilityId, TransferId),
    AddOutput(FacilityId, TransferId),
    AddIngredient(RecipeId, ItemId),
    /// A byproduct if the recipe already has a product.
    AddProduct(RecipeId, ItemId),
    /// A new recipe on the same machine with the same product, at a rate of 0.
    AddAlternate {
        of: RecipeId,
        id: RecipeId,
        product: ItemId,
    },
    Part(PartId, PartEdit),
    Machine(MachineId, MachineEdit),
    Recipe(RecipeId, RecipeEdit),
    Item(RecipeId, ItemId, ItemEdit),
    Facility(FacilityId, FacilityEdit),
    Process(FacilityId, ProcessId, ProcessEdit),
    Transfer(TransferId, TransferEdit),
    /// Any record but the augmenters.
    Delete(Record),
    Augmenters(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PartEdit {
    Name(String),
    Category(String),
    Icon(Png),
    GameId(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum MachineEdit {
    Name(String),
    Plural(String),
    Icon(Png),
    Megawatts(i32),
    SpecialOutput(Option<SpecialOutput>),
    GameId(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum RecipeEdit {
    Name(String),
    Machine(MachineId),
    GameId(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemEdit {
    Part(PartId),
    Rate(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum FacilityEdit {
    Name(String),
    Category(String),
    Notes(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProcessEdit {
    Recipe(RecipeId),
    Machines(f64),
    Shards(u32),
    Amplified(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TransferEdit {
    From(FacilityId),
    To(FacilityId),
    Part(PartId),
    Rate(f64),
}

/// One row in the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Record {
    Part(PartId),
    Machine(MachineId),
    Recipe(RecipeId),
    Item(RecipeId, ItemId),
    Facility(FacilityId),
    Process(FacilityId, ProcessId),
    Transfer(TransferId),
    Augmenters,
}

/// Every record that was added, altered or removed. Look each one up in the plan to tell which.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes(BTreeSet<Record>);

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = Record> {
        self.0.iter().copied()
    }

    pub fn merge(&mut self, other: Changes) {
        self.0.extend(other.0);
    }

    fn note(&mut self, record: Record, changed: bool) {
        if changed {
            self.0.insert(record);
        }
    }
}

impl FromIterator<Record> for Changes {
    fn from_iter<I: IntoIterator<Item = Record>>(records: I) -> Self {
        Self(records.into_iter().collect())
    }
}

impl IntoIterator for Changes {
    type Item = Record;
    type IntoIter = btree_set::IntoIter<Record>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    UnknownId,
    /// An add used an ID that is taken.
    DuplicateId,
    /// Not finite, or negative.
    BadNumber,
    /// An alternate needs a product to copy.
    NoProduct,
    NotDeletable,
}

impl Plan {
    /// Applies the edit, or changes nothing. Setting a value to what it already was is no change.
    pub fn apply(&mut self, edit: Edit) -> Result<Changes, EditError> {
        let mut changes = Changes::default();
        match edit {
            Edit::AddPart(id) => {
                add(&mut self.parts, id, Part::default())?;
                changes.note(Record::Part(id), true);
            }
            Edit::AddMachine(id) => {
                add(&mut self.machines, id, Machine::default())?;
                changes.note(Record::Machine(id), true);
            }
            Edit::AddRecipe(id) => {
                add(&mut self.recipes, id, Recipe::default())?;
                changes.note(Record::Recipe(id), true);
            }
            Edit::AddFacility(id) => {
                add(&mut self.facilities, id, Facility::default())?;
                changes.note(Record::Facility(id), true);
            }
            Edit::AddProcess(facility, id) => {
                let taken = |facility: &Facility| facility.processes.contains_key(&id);
                if self.facilities.values().any(taken) {
                    return Err(EditError::DuplicateId);
                }
                let processes = &mut find(&mut self.facilities, facility)?.processes;
                processes.insert(id, Process::default());
                changes.note(Record::Process(facility, id), true);
            }
            Edit::AddInput(facility, id) => {
                check(&self.facilities, facility)?;
                let transfer = Transfer {
                    to: Some(facility),
                    ..Transfer::default()
                };
                add(&mut self.transfers, id, transfer)?;
                changes.note(Record::Transfer(id), true);
            }
            Edit::AddOutput(facility, id) => {
                check(&self.facilities, facility)?;
                let transfer = Transfer {
                    from: Some(facility),
                    ..Transfer::default()
                };
                add(&mut self.transfers, id, transfer)?;
                changes.note(Record::Transfer(id), true);
            }
            Edit::AddIngredient(recipe, id) => {
                self.check_new_item(id)?;
                let items = &mut find(&mut self.recipes, recipe)?.items;
                items.insert(id, Item::empty(Role::Ingredient));
                changes.note(Record::Item(recipe, id), true);
            }
            Edit::AddProduct(recipe_id, id) => {
                self.check_new_item(id)?;
                let recipe = find(&mut self.recipes, recipe_id)?;
                let role = match recipe.product() {
                    None => Role::Product,
                    Some(_) => Role::Byproduct,
                };
                recipe.items.insert(id, Item::empty(role));
                changes.note(Record::Item(recipe_id, id), true);
            }
            Edit::AddAlternate { of, id, product } => {
                self.check_new_item(product)?;
                let original = self.recipes.get(&of).ok_or(EditError::UnknownId)?;
                let item = Item {
                    part: original.product().ok_or(EditError::NoProduct)?.part,
                    ..Item::empty(Role::Product)
                };
                let alternate = Recipe {
                    name: format!("{} (copy)", original.name),
                    machine: original.machine,
                    items: BTreeMap::from([(product, item)]),
                    game_id: None,
                };
                add(&mut self.recipes, id, alternate)?;
                changes.note(Record::Recipe(id), true);
                changes.note(Record::Item(id, product), true);
            }
            Edit::Part(id, edit) => {
                let part = find(&mut self.parts, id)?;
                let changed = match edit {
                    PartEdit::Name(name) => set(&mut part.name, name),
                    PartEdit::Category(category) => set(&mut part.category, category),
                    PartEdit::Icon(icon) => set(&mut part.icon, Some(icon)),
                    PartEdit::GameId(id) => set(&mut part.game_id, Some(id)),
                };
                changes.note(Record::Part(id), changed);
            }
            Edit::Machine(id, edit) => {
                let machine = find(&mut self.machines, id)?;
                let changed = match edit {
                    MachineEdit::Name(name) => set(&mut machine.name, name),
                    MachineEdit::Plural(plural) => set(&mut machine.plural, plural),
                    MachineEdit::Icon(icon) => set(&mut machine.icon, Some(icon)),
                    MachineEdit::Megawatts(megawatts) => set(&mut machine.megawatts, megawatts),
                    MachineEdit::SpecialOutput(output) => set(&mut machine.special_output, output),
                    MachineEdit::GameId(id) => set(&mut machine.game_id, Some(id)),
                };
                changes.note(Record::Machine(id), changed);
            }
            Edit::Recipe(id, edit) => {
                let recipe = find(&mut self.recipes, id)?;
                let changed = match edit {
                    RecipeEdit::Name(name) => set(&mut recipe.name, name),
                    RecipeEdit::Machine(machine) => {
                        set(&mut recipe.machine, Some(check(&self.machines, machine)?))
                    }
                    RecipeEdit::GameId(id) => set(&mut recipe.game_id, Some(id)),
                };
                changes.note(Record::Recipe(id), changed);
            }
            Edit::Item(recipe, id, edit) => {
                let item = find(&mut find(&mut self.recipes, recipe)?.items, id)?;
                let changed = match edit {
                    ItemEdit::Part(part) => set(&mut item.part, Some(check(&self.parts, part)?)),
                    ItemEdit::Rate(rate) => set(&mut item.rate, amount(rate)?),
                };
                changes.note(Record::Item(recipe, id), changed);
            }
            Edit::Facility(id, edit) => {
                let facility = find(&mut self.facilities, id)?;
                let changed = match edit {
                    FacilityEdit::Name(name) => set(&mut facility.name, name),
                    FacilityEdit::Category(category) => set(&mut facility.category, category),
                    FacilityEdit::Notes(notes) => set(&mut facility.notes, notes),
                };
                changes.note(Record::Facility(id), changed);
            }
            Edit::Process(facility, id, edit) => {
                let process = find(&mut find(&mut self.facilities, facility)?.processes, id)?;
                let changed = match edit {
                    ProcessEdit::Recipe(recipe) => {
                        set(&mut process.recipe, Some(check(&self.recipes, recipe)?))
                    }
                    ProcessEdit::Machines(machines) => {
                        set(&mut process.machines, amount(machines)?)
                    }
                    ProcessEdit::Shards(shards) => set(&mut process.shards, shards),
                    ProcessEdit::Amplified(amplified) => set(&mut process.amplified, amplified),
                };
                changes.note(Record::Process(facility, id), changed);
            }
            Edit::Transfer(id, edit) => {
                let transfer = find(&mut self.transfers, id)?;
                let changed = match edit {
                    TransferEdit::From(facility) => {
                        set(&mut transfer.from, Some(check(&self.facilities, facility)?))
                    }
                    TransferEdit::To(facility) => {
                        set(&mut transfer.to, Some(check(&self.facilities, facility)?))
                    }
                    TransferEdit::Part(part) => {
                        set(&mut transfer.part, Some(check(&self.parts, part)?))
                    }
                    TransferEdit::Rate(rate) => set(&mut transfer.rate, amount(rate)?),
                };
                changes.note(Record::Transfer(id), changed);
            }
            Edit::Delete(record) => {
                self.delete(record, &mut changes)?;
                changes.note(record, true);
            }
            Edit::Augmenters(count) => {
                let changed = set(&mut self.augmenters, count);
                changes.note(Record::Augmenters, changed);
            }
        }
        Ok(changes)
    }

    /// Removes the record and notes whatever else that touches.
    fn delete(&mut self, record: Record, changes: &mut Changes) -> Result<(), EditError> {
        match record {
            Record::Part(id) => {
                remove(&mut self.parts, id)?;
                for (&recipe_id, recipe) in &mut self.recipes {
                    for (&item_id, item) in &mut recipe.items {
                        changes.note(Record::Item(recipe_id, item_id), clear(&mut item.part, id));
                    }
                }
                for (&transfer_id, transfer) in &mut self.transfers {
                    changes.note(Record::Transfer(transfer_id), clear(&mut transfer.part, id));
                }
            }
            Record::Machine(id) => {
                remove(&mut self.machines, id)?;
                for (&recipe_id, recipe) in &mut self.recipes {
                    changes.note(Record::Recipe(recipe_id), clear(&mut recipe.machine, id));
                }
            }
            Record::Recipe(id) => {
                let recipe = remove(&mut self.recipes, id)?;
                for &item in recipe.items.keys() {
                    changes.note(Record::Item(id, item), true);
                }
                for (&facility_id, facility) in &mut self.facilities {
                    for (&process_id, process) in &mut facility.processes {
                        changes.note(
                            Record::Process(facility_id, process_id),
                            clear(&mut process.recipe, id),
                        );
                    }
                }
            }
            Record::Item(recipe_id, id) => {
                let items = &mut find(&mut self.recipes, recipe_id)?.items;
                if remove(items, id)?.role == Role::Product
                    && let Some((&next, item)) = items
                        .iter_mut()
                        .find(|(_, item)| item.role == Role::Byproduct)
                {
                    item.role = Role::Product;
                    changes.note(Record::Item(recipe_id, next), true);
                }
            }
            Record::Facility(id) => {
                let facility = remove(&mut self.facilities, id)?;
                for &process in facility.processes.keys() {
                    changes.note(Record::Process(id, process), true);
                }
                self.transfers.retain(|&transfer_id, transfer| {
                    // Not `||`: a facility can send to itself.
                    let changed = clear(&mut transfer.from, id) | clear(&mut transfer.to, id);
                    changes.note(Record::Transfer(transfer_id), changed);
                    transfer.from.is_some() || transfer.to.is_some()
                });
            }
            Record::Process(facility, id) => {
                remove(&mut find(&mut self.facilities, facility)?.processes, id)?;
            }
            Record::Transfer(id) => {
                remove(&mut self.transfers, id)?;
            }
            Record::Augmenters => return Err(EditError::NotDeletable),
        }
        Ok(())
    }

    /// Item IDs are unique across all recipes, not only within one.
    fn check_new_item(&self, id: ItemId) -> Result<(), EditError> {
        let taken = |recipe: &Recipe| recipe.items.contains_key(&id);
        if self.recipes.values().any(taken) {
            return Err(EditError::DuplicateId);
        }
        Ok(())
    }
}

impl Item {
    fn empty(role: Role) -> Self {
        Self {
            part: None,
            role,
            rate: 0.0,
        }
    }
}

fn add<K: Ord, V>(map: &mut BTreeMap<K, V>, id: K, value: V) -> Result<(), EditError> {
    match map.entry(id) {
        Entry::Occupied(_) => Err(EditError::DuplicateId),
        Entry::Vacant(entry) => {
            entry.insert(value);
            Ok(())
        }
    }
}

fn find<K: Ord, V>(map: &mut BTreeMap<K, V>, id: K) -> Result<&mut V, EditError> {
    map.get_mut(&id).ok_or(EditError::UnknownId)
}

fn remove<K: Ord, V>(map: &mut BTreeMap<K, V>, id: K) -> Result<V, EditError> {
    map.remove(&id).ok_or(EditError::UnknownId)
}

fn check<K: Ord, V>(map: &BTreeMap<K, V>, id: K) -> Result<K, EditError> {
    if map.contains_key(&id) {
        Ok(id)
    } else {
        Err(EditError::UnknownId)
    }
}

fn amount(value: f64) -> Result<f64, EditError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(EditError::BadNumber)
    }
}

/// Returns whether the value changed.
fn set<T: PartialEq>(field: &mut T, value: T) -> bool {
    let changed = *field != value;
    *field = value;
    changed
}

/// Empties a reference to something deleted, and returns whether it was one.
fn clear<I: PartialEq>(reference: &mut Option<I>, deleted: I) -> bool {
    reference.take_if(|id| *id == deleted).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{self, byproduct, generator, half_filled, item, main, process};

    const NEW: u128 = 0xffff;
    const NEW_PART: PartId = PartId(Uuid::from_u128(NEW));
    const NEW_MACHINE: MachineId = MachineId(Uuid::from_u128(NEW));
    const NEW_RECIPE: RecipeId = RecipeId(Uuid::from_u128(NEW));
    const NEW_ITEM: ItemId = ItemId(Uuid::from_u128(NEW));
    const NEW_FACILITY: FacilityId = FacilityId(Uuid::from_u128(NEW));
    const NEW_PROCESS: ProcessId = ProcessId(Uuid::from_u128(NEW));
    const NEW_TRANSFER: TransferId = TransferId(Uuid::from_u128(NEW));

    /// Every row of the plan as the database would hold it, so without its children.
    fn rows(plan: &Plan) -> BTreeMap<Record, String> {
        let mut rows = BTreeMap::from([(Record::Augmenters, plan.augmenters.to_string())]);
        for (&id, part) in &plan.parts {
            rows.insert(Record::Part(id), format!("{part:?}"));
        }
        for (&id, machine) in &plan.machines {
            rows.insert(Record::Machine(id), format!("{machine:?}"));
        }
        for (&id, recipe) in &plan.recipes {
            let row = format!(
                "{:?} {:?} {:?}",
                recipe.name, recipe.machine, recipe.game_id
            );
            rows.insert(Record::Recipe(id), row);
            for (&item_id, item) in &recipe.items {
                rows.insert(Record::Item(id, item_id), format!("{item:?}"));
            }
        }
        for (&id, facility) in &plan.facilities {
            let Facility {
                name,
                category,
                notes,
                processes,
            } = facility;
            rows.insert(
                Record::Facility(id),
                format!("{name:?} {category:?} {notes:?}"),
            );
            for (&process_id, process) in processes {
                rows.insert(Record::Process(id, process_id), format!("{process:?}"));
            }
        }
        for (&id, transfer) in &plan.transfers {
            rows.insert(Record::Transfer(id), format!("{transfer:?}"));
        }
        rows
    }

    /// Applies the edit and checks that it reports exactly the rows that differ.
    fn apply(plan: &mut Plan, edit: Edit) -> Changes {
        let before = rows(plan);
        let label = format!("{edit:?}");
        let changes = plan.apply(edit).expect(&label);
        let after = rows(plan);
        let differing: Changes = before
            .keys()
            .chain(after.keys())
            .copied()
            .filter(|record| before.get(record) != after.get(record))
            .collect();
        assert_eq!(changes, differing, "{label}");
        changes
    }

    #[track_caller]
    fn assert_changes(plan: &mut Plan, edit: Edit, expected: &[Record]) {
        assert_eq!(
            apply(plan, edit),
            expected.iter().copied().collect::<Changes>()
        );
    }

    #[track_caller]
    fn assert_refused(plan: &Plan, edit: Edit, error: EditError) {
        let mut edited = plan.clone();
        assert_eq!(edited.apply(edit), Err(error));
        assert_eq!(edited, *plan);
    }

    #[test]
    fn changes_are_exactly_what_differs() {
        for (name, mut plan) in fixtures::all() {
            for edit in fixtures::every_edit(&plan) {
                apply(&mut plan, edit);
            }
            let empty = Plan {
                augmenters: 3,
                ..Plan::default()
            };
            assert_eq!(plan, empty, "{name}");
        }
    }

    #[test]
    fn applying_an_edit_twice_changes_nothing_more() {
        let mut plan = main::plan();
        let edit = Edit::Transfer(main::FRAMES_TO_DEPOT, TransferEdit::Rate(9.0));
        assert_changes(
            &mut plan,
            edit.clone(),
            &[Record::Transfer(main::FRAMES_TO_DEPOT)],
        );
        assert_changes(&mut plan, edit, &[]);
    }

    #[test]
    fn adds_start_with_defaults() {
        let mut plan = Plan::default();
        assert_changes(
            &mut plan,
            Edit::AddPart(NEW_PART),
            &[Record::Part(NEW_PART)],
        );
        assert_changes(
            &mut plan,
            Edit::AddMachine(NEW_MACHINE),
            &[Record::Machine(NEW_MACHINE)],
        );
        assert_changes(
            &mut plan,
            Edit::AddRecipe(NEW_RECIPE),
            &[Record::Recipe(NEW_RECIPE)],
        );
        assert_changes(
            &mut plan,
            Edit::AddFacility(NEW_FACILITY),
            &[Record::Facility(NEW_FACILITY)],
        );
        assert_changes(
            &mut plan,
            Edit::AddProcess(NEW_FACILITY, NEW_PROCESS),
            &[Record::Process(NEW_FACILITY, NEW_PROCESS)],
        );

        let part = &plan.parts[&NEW_PART];
        assert_eq!(
            (&*part.name, &*part.category),
            ("New Part", "Standard Parts")
        );
        assert_eq!(plan.machines[&NEW_MACHINE].name, "New Machine");
        assert_eq!(plan.recipes[&NEW_RECIPE].name, "New Recipe");
        let facility = &plan.facilities[&NEW_FACILITY];
        assert_eq!(
            (&*facility.name, &*facility.category),
            ("New Facility", "Facilities")
        );
        assert_eq!(facility.processes[&NEW_PROCESS], Process::default());
    }

    #[test]
    fn new_transfers_have_one_end() {
        let mut plan = main::plan();
        let record = Record::Transfer(NEW_TRANSFER);
        assert_changes(
            &mut plan,
            Edit::AddInput(main::DEPOT, NEW_TRANSFER),
            &[record],
        );
        let transfer = &plan.transfers[&NEW_TRANSFER];
        assert_eq!((transfer.from, transfer.to), (None, Some(main::DEPOT)));

        assert_changes(&mut plan, Edit::Delete(record), &[record]);
        assert_changes(
            &mut plan,
            Edit::AddOutput(main::DEPOT, NEW_TRANSFER),
            &[record],
        );
        let transfer = &plan.transfers[&NEW_TRANSFER];
        assert_eq!((transfer.from, transfer.to), (Some(main::DEPOT), None));
    }

    #[test]
    fn the_first_product_added_is_the_product() {
        let mut plan = Plan::default();
        apply(&mut plan, Edit::AddRecipe(NEW_RECIPE));
        let ids = [0, 1, 2, 3].map(|n| item(NEW_RECIPE, n));
        apply(&mut plan, Edit::AddIngredient(NEW_RECIPE, ids[0]));
        for id in &ids[1..] {
            assert_changes(
                &mut plan,
                Edit::AddProduct(NEW_RECIPE, *id),
                &[Record::Item(NEW_RECIPE, *id)],
            );
        }
        let roles = plan.recipes[&NEW_RECIPE]
            .items
            .values()
            .map(|item| item.role);
        assert!(roles.eq([
            Role::Ingredient,
            Role::Product,
            Role::Byproduct,
            Role::Byproduct
        ]));
    }

    #[test]
    fn removing_the_product_promotes_the_first_byproduct() {
        let mut plan = byproduct::plan();
        let recipe = byproduct::MAKE_PLASTIC;
        let record = |n| Record::Item(recipe, item(recipe, n));
        assert_changes(&mut plan, Edit::Delete(record(1)), &[record(1), record(2)]);
        let product = plan.recipes[&recipe].product().unwrap();
        assert_eq!(product.part, Some(byproduct::RESIDUE));
        // A byproduct or an ingredient goes alone, and so does a product with nothing after it.
        assert_changes(&mut plan, Edit::Delete(record(3)), &[record(3)]);
        assert_changes(&mut plan, Edit::Delete(record(0)), &[record(0)]);
        assert_changes(&mut plan, Edit::Delete(record(2)), &[record(2)]);
    }

    #[test]
    fn an_alternate_copies_the_machine_and_product() {
        let mut plan = main::plan();
        assert_changes(
            &mut plan,
            Edit::AddAlternate {
                of: main::MAKE_SCREWS,
                id: NEW_RECIPE,
                product: NEW_ITEM,
            },
            &[
                Record::Recipe(NEW_RECIPE),
                Record::Item(NEW_RECIPE, NEW_ITEM),
            ],
        );
        let item = Item {
            part: Some(main::SCREWS),
            role: Role::Product,
            rate: 0.0,
        };
        assert_eq!(
            plan.recipes[&NEW_RECIPE],
            Recipe {
                game_id: None,
                name: "Screws (copy)".into(),
                machine: Some(main::CONSTRUCTOR),
                items: [(NEW_ITEM, item)].into(),
            }
        );
    }

    #[test]
    fn deleting_a_part_empties_references_to_it() {
        let mut plan = main::plan();
        let item = |recipe, n| Record::Item(recipe, item(recipe, n));
        assert_changes(
            &mut plan,
            Edit::Delete(Record::Part(main::IRON_PLATE)),
            &[
                Record::Part(main::IRON_PLATE),
                item(main::MAKE_IRON_PLATE, 1),
                item(main::MAKE_REINFORCED_IRON_PLATE, 0),
                item(main::BOLTED_IRON_PLATE, 0),
                Record::Transfer(main::PLATES_TO_FRAME_WORKS),
            ],
        );
        assert_eq!(plan.transfers[&main::PLATES_TO_FRAME_WORKS].part, None);
    }

    #[test]
    fn deleting_a_machine_empties_references_to_it() {
        let mut plan = main::plan();
        assert_changes(
            &mut plan,
            Edit::Delete(Record::Machine(main::SMELTER)),
            &[
                Record::Machine(main::SMELTER),
                Record::Recipe(main::MAKE_IRON_INGOT),
            ],
        );
        assert_eq!(plan.recipes[&main::MAKE_IRON_INGOT].machine, None);
    }

    #[test]
    fn deleting_a_recipe_takes_its_items_and_empties_processes() {
        let mut plan = main::plan();
        let recipe = main::MAKE_SCREWS;
        let run = process(main::FRAME_WORKS, 2);
        assert_changes(
            &mut plan,
            Edit::Delete(Record::Recipe(recipe)),
            &[
                Record::Recipe(recipe),
                Record::Item(recipe, item(recipe, 0)),
                Record::Item(recipe, item(recipe, 1)),
                Record::Process(main::FRAME_WORKS, run),
            ],
        );
        let run = &plan.facilities[&main::FRAME_WORKS].processes[&run];
        assert_eq!((run.recipe, run.machines), (None, 4.5));
    }

    #[test]
    fn deleting_a_facility_takes_its_processes_and_detaches_transfers() {
        let mut plan = main::plan();
        assert_changes(
            &mut plan,
            Edit::Delete(Record::Facility(main::FRAME_WORKS)),
            &[
                Record::Facility(main::FRAME_WORKS),
                Record::Process(main::FRAME_WORKS, process(main::FRAME_WORKS, 0)),
                Record::Process(main::FRAME_WORKS, process(main::FRAME_WORKS, 1)),
                Record::Process(main::FRAME_WORKS, process(main::FRAME_WORKS, 2)),
                Record::Transfer(main::RODS_TO_FRAME_WORKS),
                Record::Transfer(main::PLATES_TO_FRAME_WORKS),
                Record::Transfer(main::FRAMES_TO_DEPOT),
            ],
        );
        // The other end keeps its row.
        assert_eq!(plan.transfers.len(), 6);
        assert_eq!(plan.transfers[&main::FRAMES_TO_DEPOT].from, None);

        assert_changes(
            &mut plan,
            Edit::Delete(Record::Facility(main::DEPOT)),
            &[
                Record::Facility(main::DEPOT),
                Record::Transfer(main::FRAMES_TO_DEPOT),
            ],
        );
        assert!(!plan.transfers.contains_key(&main::FRAMES_TO_DEPOT));
    }

    #[test]
    fn deleting_a_facility_removes_transfers_with_no_other_end() {
        let mut plan = half_filled::plan();
        apply(
            &mut plan,
            Edit::Transfer(
                half_filled::EMPTY_OUTPUT,
                TransferEdit::To(half_filled::WORKSHOP),
            ),
        );
        apply(
            &mut plan,
            Edit::Delete(Record::Facility(half_filled::WORKSHOP)),
        );
        // Only the one from the other facility is left, not even the one from it to itself.
        assert!(plan.transfers.keys().eq([&half_filled::INPUT_WITHOUT_PART]));
    }

    #[test]
    fn deleting_a_row_affects_nothing_else() {
        let mut plan = main::plan();
        for record in [
            Record::Process(main::FRAME_WORKS, process(main::FRAME_WORKS, 0)),
            Record::Transfer(main::ORE_TO_SMELTERY),
        ] {
            assert_changes(&mut plan, Edit::Delete(record), &[record]);
        }
    }

    #[test]
    fn setting_a_value_reports_its_own_record() {
        let mut plan = generator::plan();
        let (part, machine) = (generator::COAL, generator::COAL_GENERATOR);
        let (recipe, facility) = (generator::BURN_COAL, generator::POWER_PLANT);
        let coal = item(recipe, 0);
        let run = process(facility, 0);
        let transfer = generator::WATER_TO_POWER_PLANT;
        let icon: Png = [1, 2, 3].into();
        for (edit, record) in [
            (
                Edit::Part(part, PartEdit::Name("Peat".into())),
                Record::Part(part),
            ),
            (
                Edit::Part(part, PartEdit::Category("Fuel".into())),
                Record::Part(part),
            ),
            (
                Edit::Part(part, PartEdit::Icon(icon.clone())),
                Record::Part(part),
            ),
            (
                Edit::Machine(machine, MachineEdit::Name("Burner".into())),
                Record::Machine(machine),
            ),
            (
                Edit::Machine(machine, MachineEdit::Plural("Burners".into())),
                Record::Machine(machine),
            ),
            (
                Edit::Machine(machine, MachineEdit::Icon(icon)),
                Record::Machine(machine),
            ),
            (
                Edit::Machine(machine, MachineEdit::Megawatts(-150)),
                Record::Machine(machine),
            ),
            (
                Edit::Machine(machine, MachineEdit::SpecialOutput(None)),
                Record::Machine(machine),
            ),
            (
                Edit::Recipe(recipe, RecipeEdit::Name("Burn".into())),
                Record::Recipe(recipe),
            ),
            (
                Edit::Recipe(recipe, RecipeEdit::Machine(generator::WATER_EXTRACTOR)),
                Record::Recipe(recipe),
            ),
            (
                Edit::Item(recipe, coal, ItemEdit::Part(generator::WATER)),
                Record::Item(recipe, coal),
            ),
            (
                Edit::Item(recipe, coal, ItemEdit::Rate(7.5)),
                Record::Item(recipe, coal),
            ),
            (
                Edit::Facility(facility, FacilityEdit::Name("Plant".into())),
                Record::Facility(facility),
            ),
            (
                Edit::Facility(facility, FacilityEdit::Category("Energy".into())),
                Record::Facility(facility),
            ),
            (
                Edit::Facility(facility, FacilityEdit::Notes("loud".into())),
                Record::Facility(facility),
            ),
            (
                Edit::Process(facility, run, ProcessEdit::Recipe(generator::EXTRACT_WATER)),
                Record::Process(facility, run),
            ),
            (
                Edit::Process(facility, run, ProcessEdit::Machines(5.0)),
                Record::Process(facility, run),
            ),
            (
                Edit::Process(facility, run, ProcessEdit::Shards(1)),
                Record::Process(facility, run),
            ),
            (
                Edit::Process(facility, run, ProcessEdit::Amplified(true)),
                Record::Process(facility, run),
            ),
            (
                Edit::Transfer(transfer, TransferEdit::From(facility)),
                Record::Transfer(transfer),
            ),
            (
                Edit::Transfer(transfer, TransferEdit::To(generator::PUMP_HOUSE)),
                Record::Transfer(transfer),
            ),
            (
                Edit::Transfer(transfer, TransferEdit::Part(part)),
                Record::Transfer(transfer),
            ),
            (
                Edit::Transfer(transfer, TransferEdit::Rate(1.0)),
                Record::Transfer(transfer),
            ),
            (Edit::Augmenters(2), Record::Augmenters),
        ] {
            assert_changes(&mut plan, edit, &[record]);
        }
    }

    #[test]
    fn unknown_ids_are_refused() {
        let plan = main::plan();
        let (recipe, facility) = (main::MAKE_SCREWS, main::ROD_MILL);
        let (rod, run) = (item(recipe, 0), process(facility, 0));
        let transfer = main::ORE_TO_SMELTERY;
        for edit in [
            Edit::AddProcess(NEW_FACILITY, NEW_PROCESS),
            Edit::AddInput(NEW_FACILITY, NEW_TRANSFER),
            Edit::AddOutput(NEW_FACILITY, NEW_TRANSFER),
            Edit::AddIngredient(NEW_RECIPE, NEW_ITEM),
            Edit::AddProduct(NEW_RECIPE, NEW_ITEM),
            Edit::AddAlternate {
                of: NEW_RECIPE,
                id: NEW_RECIPE,
                product: NEW_ITEM,
            },
            Edit::Part(NEW_PART, PartEdit::Name("x".into())),
            Edit::Machine(NEW_MACHINE, MachineEdit::Megawatts(1)),
            Edit::Recipe(NEW_RECIPE, RecipeEdit::Name("x".into())),
            Edit::Recipe(recipe, RecipeEdit::Machine(NEW_MACHINE)),
            Edit::Item(NEW_RECIPE, rod, ItemEdit::Rate(1.0)),
            Edit::Item(recipe, NEW_ITEM, ItemEdit::Rate(1.0)),
            Edit::Item(main::CAST_SCREWS, rod, ItemEdit::Rate(1.0)),
            Edit::Item(recipe, rod, ItemEdit::Part(NEW_PART)),
            Edit::Facility(NEW_FACILITY, FacilityEdit::Name("x".into())),
            Edit::Process(NEW_FACILITY, run, ProcessEdit::Shards(1)),
            Edit::Process(facility, NEW_PROCESS, ProcessEdit::Shards(1)),
            Edit::Process(facility, run, ProcessEdit::Recipe(NEW_RECIPE)),
            Edit::Transfer(NEW_TRANSFER, TransferEdit::Rate(1.0)),
            Edit::Transfer(transfer, TransferEdit::From(NEW_FACILITY)),
            Edit::Transfer(transfer, TransferEdit::To(NEW_FACILITY)),
            Edit::Transfer(transfer, TransferEdit::Part(NEW_PART)),
            Edit::Delete(Record::Part(NEW_PART)),
            Edit::Delete(Record::Machine(NEW_MACHINE)),
            Edit::Delete(Record::Recipe(NEW_RECIPE)),
            Edit::Delete(Record::Item(main::CAST_SCREWS, rod)),
            Edit::Delete(Record::Facility(NEW_FACILITY)),
            Edit::Delete(Record::Process(main::DEPOT, run)),
            Edit::Delete(Record::Transfer(NEW_TRANSFER)),
        ] {
            assert_refused(&plan, edit, EditError::UnknownId);
        }
    }

    #[test]
    fn taken_ids_are_refused() {
        let plan = main::plan();
        let taken = item(main::MAKE_SCREWS, 0);
        for edit in [
            Edit::AddPart(main::SCREWS),
            Edit::AddMachine(main::MINER),
            Edit::AddRecipe(main::MAKE_SCREWS),
            Edit::AddFacility(main::DEPOT),
            Edit::AddInput(main::DEPOT, main::ORE_TO_SMELTERY),
            Edit::AddOutput(main::DEPOT, main::ORE_TO_SMELTERY),
            // Taken by another facility or recipe.
            Edit::AddProcess(main::DEPOT, process(main::ROD_MILL, 0)),
            Edit::AddIngredient(main::CAST_SCREWS, taken),
            Edit::AddProduct(main::CAST_SCREWS, taken),
            Edit::AddAlternate {
                of: main::CAST_SCREWS,
                id: NEW_RECIPE,
                product: taken,
            },
            Edit::AddAlternate {
                of: main::CAST_SCREWS,
                id: main::MAKE_SCREWS,
                product: NEW_ITEM,
            },
        ] {
            assert_refused(&plan, edit, EditError::DuplicateId);
        }
    }

    #[test]
    fn bad_numbers_are_refused() {
        let plan = main::plan();
        let (recipe, facility) = (main::MAKE_SCREWS, main::ROD_MILL);
        for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5] {
            for edit in [
                Edit::Item(recipe, item(recipe, 0), ItemEdit::Rate(number)),
                Edit::Process(
                    facility,
                    process(facility, 0),
                    ProcessEdit::Machines(number),
                ),
                Edit::Transfer(main::ORE_TO_SMELTERY, TransferEdit::Rate(number)),
            ] {
                assert_refused(&plan, edit, EditError::BadNumber);
            }
        }
    }

    #[test]
    fn other_refusals() {
        assert_refused(
            &half_filled::plan(),
            Edit::AddAlternate {
                of: half_filled::EMPTY_RECIPE,
                id: NEW_RECIPE,
                product: NEW_ITEM,
            },
            EditError::NoProduct,
        );
        assert_refused(
            &main::plan(),
            Edit::Delete(Record::Augmenters),
            EditError::NotDeletable,
        );
    }

    #[test]
    fn merging_changes_keeps_each_record_once() {
        let mut plan = main::plan();
        let mut changes = Changes::default();
        assert!(changes.is_empty());
        for rate in [1.0, 2.0] {
            let edit = Edit::Transfer(main::ORE_TO_SMELTERY, TransferEdit::Rate(rate));
            changes.merge(apply(&mut plan, edit));
        }
        changes.merge(apply(&mut plan, Edit::Augmenters(1)));
        assert!(
            changes
                .iter()
                .eq([Record::Transfer(main::ORE_TO_SMELTERY), Record::Augmenters])
        );
    }
}
