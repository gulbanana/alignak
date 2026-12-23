//! The plan and everything computed from it. No Rune, no I/O, no clock.

pub mod balance;
pub mod catalogue;
pub mod edit;
pub mod format;
pub mod power;
pub mod query;

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

macro_rules! ids {
    ($($name:ident),*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub Uuid);
    )*};
}

ids!(
    PartId, MachineId, RecipeId, ItemId, FacilityId, ProcessId, TransferId
);

/// PNG bytes, shared so that copying the plan stays cheap.
pub type Png = Arc<[u8]>;

/// Everything the user has entered. Change it only through [`Plan::apply`].
///
/// Maps are in ID order, which is creation order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub parts: BTreeMap<PartId, Part>,
    pub machines: BTreeMap<MachineId, Machine>,
    pub recipes: BTreeMap<RecipeId, Recipe>,
    pub facilities: BTreeMap<FacilityId, Facility>,
    pub transfers: BTreeMap<TransferId, Transfer>,
    pub augmenters: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub category: String,
    pub icon: Option<Png>,
    /// What the game calls it, if it was imported. Another import finds it by this.
    pub game_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    /// Empty: use the name.
    pub plural: String,
    pub icon: Option<Png>,
    /// Negative: a generator.
    pub megawatts: i32,
    pub special_output: Option<SpecialOutput>,
    /// What the game calls it, if it was imported. Another import finds it by this.
    pub game_id: Option<String>,
}

/// Something a machine makes that isn't a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialOutput {
    Power,
    Transport,
    Coupons,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub name: String,
    pub machine: Option<MachineId>,
    pub items: BTreeMap<ItemId, Item>,
    /// What the game calls it, if it was imported. Another import finds it by this.
    pub game_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub part: Option<PartId>,
    pub role: Role,
    /// Per minute.
    pub rate: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Ingredient,
    Product,
    Byproduct,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Facility {
    pub name: String,
    pub category: String,
    pub notes: String,
    pub processes: BTreeMap<ProcessId, Process>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Process {
    pub recipe: Option<RecipeId>,
    /// A fraction is one underclocked machine.
    pub machines: f64,
    pub shards: u32,
    pub amplified: bool,
}

/// A part moved between two facilities. At least one end is always set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transfer {
    pub from: Option<FacilityId>,
    pub to: Option<FacilityId>,
    pub part: Option<PartId>,
    /// Per minute.
    pub rate: f64,
}

impl Default for Part {
    fn default() -> Self {
        Self {
            name: "New Part".into(),
            category: "Standard Parts".into(),
            icon: None,
            game_id: None,
        }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            name: "New Machine".into(),
            plural: String::new(),
            icon: None,
            megawatts: 0,
            special_output: None,
            game_id: None,
        }
    }
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            name: "New Recipe".into(),
            machine: None,
            items: BTreeMap::new(),
            game_id: None,
        }
    }
}

impl Default for Facility {
    fn default() -> Self {
        Self {
            name: "New Facility".into(),
            category: "Facilities".into(),
            notes: String::new(),
            processes: BTreeMap::new(),
        }
    }
}

impl Machine {
    /// The heading for a count of these.
    pub fn plural(&self) -> &str {
        if self.plural.is_empty() {
            &self.name
        } else {
            &self.plural
        }
    }
}

impl Recipe {
    pub fn product(&self) -> Option<&Item> {
        self.items.values().find(|item| item.role == Role::Product)
    }
}

impl Process {
    /// How many times over the recipe runs.
    pub fn runs(&self) -> f64 {
        self.machines + 0.5 * f64::from(self.shards)
    }

    /// How many machines to build, counting an underclocked one as a whole one.
    pub fn whole_machines(&self) -> u64 {
        self.machines.ceil() as u64
    }
}

impl Plan {
    /// Transfers into a facility.
    pub fn inputs(&self, to: FacilityId) -> impl Iterator<Item = (TransferId, &Transfer)> {
        self.transfers
            .iter()
            .filter(move |(_, transfer)| transfer.to == Some(to))
            .map(|(&id, transfer)| (id, transfer))
    }

    /// Transfers out of a facility.
    pub fn outputs(&self, from: FacilityId) -> impl Iterator<Item = (TransferId, &Transfer)> {
        self.transfers
            .iter()
            .filter(move |(_, transfer)| transfer.from == Some(from))
            .map(|(&id, transfer)| (id, transfer))
    }

    /// A facility's processes, or nothing if there is no such facility.
    fn processes(&self, facility: FacilityId) -> impl Iterator<Item = &Process> {
        self.facilities
            .get(&facility)
            .into_iter()
            .flat_map(|facility| facility.processes.values())
    }

    fn recipe_of(&self, process: &Process) -> Option<&Recipe> {
        self.recipes.get(&process.recipe?)
    }

    fn machine_of(&self, process: &Process) -> Option<&Machine> {
        self.machines.get(&self.recipe_of(process)?.machine?)
    }
}
