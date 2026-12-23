//! The game's description of itself: a UTF-16 JSON list of classes, grouped by the native class
//! that each derives from. Every value is text, some of it in Unreal's own notation:
//!
//! ```text
//! ((ItemClass="/Script/Engine.BlueprintGeneratedClass'/Game/…/Desc_Coal.Desc_Coal_C'",Amount=3))
//! ```

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::model::SpecialOutput;
use crate::model::catalogue::{Catalogue, GameMachine, GamePart, GameRecipe};

pub struct Docs {
    /// Without icons.
    pub catalogue: Catalogue,
    /// Where the icon of each part and machine is, by its ID.
    pub textures: HashMap<String, String>,
}

/// One entry, and the name of its native class, such as `FGRecipe`.
struct Class<'j> {
    native: &'j str,
    name: &'j str,
    values: &'j Value,
}

impl<'j> Class<'j> {
    fn text(&self, key: &str) -> Result<&'j str, String> {
        self.values[key]
            .as_str()
            .ok_or_else(|| format!("{} has no {key}", self.name))
    }

    fn number(&self, key: &str) -> Result<f64, String> {
        let text = self.text(key)?;
        match text.parse() {
            Ok(number) if f64::is_finite(number) => Ok(number),
            _ => Err(format!("{key} of {} is “{text}”", self.name)),
        }
    }

    /// A number to divide by.
    fn positive(&self, key: &str) -> Result<f64, String> {
        match self.number(key)? {
            number if number > 0.0 => Ok(number),
            number => Err(format!("{key} of {} is {number}", self.name)),
        }
    }

    fn display_name(&self) -> Result<String, String> {
        Ok(self.text("mDisplayName")?.replace('\u{a0}', " "))
    }

    /// The path of its icon, without `/Game/` or the name of the object in the file.
    fn texture(&self) -> Option<String> {
        let texture = self.values["mPersistentBigIcon"].as_str()?;
        let path = texture.strip_prefix("Texture2D /Game/")?;
        Some(path.rsplit_once('.')?.0.to_owned())
    }

    fn is_fluid(&self) -> bool {
        matches!(self.values["mForm"].as_str(), Some("RF_LIQUID" | "RF_GAS"))
    }

    /// The game counts fluids in litres, but shows cubic metres.
    fn shown(&self, amount: f64) -> f64 {
        if self.is_fluid() {
            amount / 1000.0
        } else {
            amount
        }
    }
}

type Classes<'j> = HashMap<&'j str, Class<'j>>;

pub fn parse(bytes: &[u8]) -> Result<Docs, String> {
    let json: Value = serde_json::from_str(&decode(bytes)?).map_err(|error| error.to_string())?;
    let groups = json.as_array().ok_or("it isn't a list")?;
    // In the order of the file, which is roughly the order in which the game was made.
    let mut order = Vec::new();
    let mut classes = Classes::new();
    for group in groups {
        let native = group["NativeClass"].as_str().and_then(class_name);
        let native = native.ok_or("a group has no NativeClass")?;
        for values in group["Classes"].as_array().into_iter().flatten() {
            let name = values["ClassName"].as_str();
            let name = name.ok_or_else(|| format!("one {native} has no ClassName"))?;
            let class = Class {
                native,
                name,
                values,
            };
            if classes.insert(name, class).is_none() {
                order.push(name);
            }
        }
    }
    let ordered = || order.iter().map(|&name| &classes[name]);

    let mut textures = HashMap::new();
    let mut machines = Vec::new();
    for class in ordered() {
        if let Some(machine) = machine(class)? {
            // A machine's icon belongs to the item that stands for it in the build menu.
            let descriptor = class.name.replacen("Build_", "Desc_", 1);
            let texture = classes.get(&*descriptor).and_then(Class::texture);
            textures.extend(texture.map(|texture| (machine.id.clone(), texture)));
            machines.push(machine);
        }
    }

    let mut recipes = Vec::new();
    for class in ordered() {
        recipes.extend(extraction(class, &classes)?);
        recipes.extend(burning(class, &classes)?);
        // These only need to be running.
        if matches!(
            class.native,
            "FGBuildableGeneratorGeoThermal" | "FGBuildableFrackingActivator"
        ) {
            recipes.push(GameRecipe {
                id: class.name.to_owned(),
                name: class.display_name()?,
                machine: class.name.to_owned(),
                ingredients: Vec::new(),
                products: Vec::new(),
            });
        }
    }
    let mut alternates = Vec::new();
    // Which parts a space elevator takes can only be told from their recipes.
    let mut project_parts = Vec::new();
    for class in ordered().filter(|class| class.native == "FGRecipe") {
        let Some(mut recipe) = manufacture(class, &machines, &classes)? else {
            continue;
        };
        if class.text("mGameplayTags")?.contains("Recipe.SpacePart") {
            project_parts.extend(recipe.products.first().map(|(part, _)| part.clone()));
        }
        match recipe.name.strip_prefix("Alternate: ") {
            Some(name) => {
                recipe.name = name.to_owned();
                alternates.push(recipe);
            }
            None => recipes.push(recipe),
        }
    }
    recipes.extend(alternates);

    // Only what some recipe uses. The rest is buildings, equipment and scenery.
    let mut used = BTreeMap::new();
    for (part, _) in recipes
        .iter()
        .flat_map(|recipe| recipe.ingredients.iter().chain(&recipe.products))
    {
        let place = used.len();
        used.entry(part.as_str()).or_insert(place);
    }
    let mut used: Vec<_> = used.into_iter().collect();
    used.sort_by_key(|&(_, place)| place);
    let mut parts = Vec::new();
    for (id, _) in used {
        let class = &classes[id];
        let texture = class.texture();
        let seasonal = texture.as_ref().is_some_and(|t| t.contains("/Events/"));
        let category = if seasonal {
            "FICSMAS"
        } else if class.native == "FGResourceDescriptor" {
            "Raw Resources"
        } else if class.is_fluid() {
            "Fluids"
        } else if project_parts.iter().any(|part| part == id) {
            "Project Parts"
        } else if class.native.starts_with("FGAmmoType") || class.native == "FGEquipmentDescriptor"
        {
            "Equipment"
        } else {
            "Standard Parts"
        };
        textures.extend(texture.map(|texture| (id.to_owned(), texture)));
        parts.push(GamePart {
            id: id.to_owned(),
            name: class.display_name()?,
            category: category.to_owned(),
            icon: None,
        });
    }
    if parts.is_empty() || machines.is_empty() {
        return Err("it lists no parts or no machines".into());
    }
    Ok(Docs {
        catalogue: Catalogue {
            parts,
            machines,
            recipes,
        },
        textures,
    })
}

fn decode(bytes: &[u8]) -> Result<String, String> {
    let Some(utf16) = bytes.strip_prefix(b"\xff\xfe") else {
        // In case somebody has converted it.
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        return Ok(text.trim_start_matches('\u{feff}').to_owned());
    };
    let units: Vec<_> = utf16
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).map_err(|error| error.to_string())
}

/// `Desc_Coal_C`, from any path to it.
fn class_name(path: &str) -> Option<&str> {
    let name = path.trim_end_matches('\'').rsplit(['.', '/']).next()?;
    (!name.is_empty()).then_some(name)
}

/// The classes in a list, each with the text between it and the next.
fn listed(list: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut pieces = list.split('"').skip(1);
    std::iter::from_fn(move || {
        let path = pieces.next()?;
        Some((class_name(path)?, pieces.next()?))
    })
}

fn find<'c, 'j>(classes: &'c Classes<'j>, name: &str) -> Result<&'c Class<'j>, String> {
    let class = classes.get(name);
    class.ok_or_else(|| format!("it mentions {name}, but doesn't describe it"))
}

fn machine(class: &Class) -> Result<Option<GameMachine>, String> {
    let (megawatts, special_output) = match class.native {
        "FGBuildableManufacturer"
        | "FGBuildableResourceExtractor"
        | "FGBuildableWaterPump"
        | "FGBuildableFrackingExtractor"
        | "FGBuildableFrackingActivator" => (class.number("mPowerConsumption")?, None),
        // It depends on the recipe, and swings while it runs. A plan has one number per machine.
        "FGBuildableManufacturerVariablePower" => {
            let least = class.number("mEstimatedMininumPowerConsumption")?;
            let most = class.number("mEstimatedMaximumPowerConsumption")?;
            ((least + most) / 2.0, None)
        }
        "FGBuildableGeneratorFuel" | "FGBuildableGeneratorNuclear" => (
            -class.number("mPowerProduction")?,
            Some(SpecialOutput::Power),
        ),
        // The average over its cycle, on a normal geyser.
        "FGBuildableGeneratorGeoThermal" => {
            let base = class.number("mVariablePowerProductionConstant")?;
            let swing = class.number("mVariablePowerProductionFactor")?;
            (-(base + swing), Some(SpecialOutput::Power))
        }
        "FGBuildableResourceSink" => (
            class.number("mPowerConsumption")?,
            Some(SpecialOutput::Coupons),
        ),
        _ => return Ok(None),
    };
    let name = class.display_name()?;
    Ok(Some(GameMachine {
        id: class.name.to_owned(),
        plural: plural(&name),
        name,
        icon: None,
        megawatts: megawatts.round() as i32,
        special_output,
    }))
}

/// The English plural of a machine's name: "Foundries", "Miners Mk.1".
fn plural(name: &str) -> String {
    let (noun, model) = match name.find(" Mk.") {
        Some(at) => name.split_at(at),
        None => (name, ""),
    };
    match noun.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'i', 'o', 'u']) => format!("{stem}ies{model}"),
        _ => format!("{noun}s{model}"),
    }
}

/// What a machine takes out of the ground, on a node of normal purity.
fn extraction(class: &Class, classes: &Classes) -> Result<Vec<GameRecipe>, String> {
    if !matches!(
        class.native,
        "FGBuildableResourceExtractor" | "FGBuildableWaterPump" | "FGBuildableFrackingExtractor"
    ) {
        return Ok(Vec::new());
    }
    let mut resources: Vec<_> = if class.text("mOnlyAllowCertainResources")? == "True" {
        listed(class.text("mAllowedResources")?)
            .map(|(name, _)| find(classes, name))
            .collect::<Result<_, _>>()?
    } else {
        let forms = class.text("mAllowedResourceForms")?;
        let allowed = |resource: &&Class| {
            let form = resource.values["mForm"].as_str();
            resource.native == "FGResourceDescriptor" && form.is_some_and(|f| forms.contains(f))
        };
        classes.values().filter(allowed).collect()
    };
    resources.sort_by_key(|resource| resource.name);
    let machine = class.display_name()?;
    let per_minute =
        class.number("mItemsPerCycle")? * 60.0 / class.positive("mExtractCycleTime")?;
    resources
        .into_iter()
        .map(|resource| {
            Ok(GameRecipe {
                id: format!("{}/{}", class.name, resource.name),
                name: format!("{} ({machine})", resource.display_name()?),
                machine: class.name.to_owned(),
                ingredients: Vec::new(),
                products: vec![(resource.name.to_owned(), resource.shown(per_minute))],
            })
        })
        .collect()
}

/// What a generator burns, and any waste.
fn burning(class: &Class, classes: &Classes) -> Result<Vec<GameRecipe>, String> {
    if !matches!(
        class.native,
        "FGBuildableGeneratorFuel" | "FGBuildableGeneratorNuclear"
    ) {
        return Ok(Vec::new());
    }
    let machine = class.display_name()?;
    // Fuel's energy is in megajoules.
    let energy = class.number("mPowerProduction")? * 60.0;
    let fuels = class.values["mFuel"].as_array().into_iter().flatten();
    let mut recipes = Vec::new();
    for entry in fuels {
        let named = |key: &str| match entry[key].as_str() {
            None | Some("") => Ok(None),
            Some(name) => find(classes, name).map(Some),
        };
        let fuel =
            named("mFuelClass")?.ok_or_else(|| format!("{machine} has a fuel with no name"))?;
        let burnt = energy / fuel.positive("mEnergyValue")?;
        let mut ingredients = vec![(fuel.name.to_owned(), fuel.shown(burnt))];
        if let Some(coolant) = named("mSupplementalResourceClass")? {
            let amount = energy * class.number("mSupplementalToPowerRatio")?;
            ingredients.push((coolant.name.to_owned(), coolant.shown(amount)));
        }
        let mut products = Vec::new();
        if let Some(waste) = named("mByproduct")? {
            let each = entry["mByproductAmount"].as_str();
            let each: f64 = each
                .and_then(|each| each.parse().ok())
                .ok_or_else(|| format!("{machine} makes an unknown amount of waste"))?;
            products.push((waste.name.to_owned(), waste.shown(burnt * each)));
        }
        recipes.push(GameRecipe {
            id: format!("{}/{}", class.name, fuel.name),
            name: format!("{machine} ({})", fuel.display_name()?),
            machine: class.name.to_owned(),
            ingredients,
            products,
        });
    }
    Ok(recipes)
}

/// A recipe for a machine. Those for the build gun or for making things by hand are left out.
fn manufacture(
    class: &Class,
    machines: &[GameMachine],
    classes: &Classes,
) -> Result<Option<GameRecipe>, String> {
    let makers = class.text("mProducedIn")?;
    let maker = listed(makers).find_map(|(name, _)| machines.iter().find(|m| m.id == name));
    let Some(maker) = maker else {
        return Ok(None);
    };
    let speed = find(classes, &maker.id)?.positive("mManufacturingSpeed")?;
    let per_minute = 60.0 * speed / class.positive("mManufactoringDuration")?;
    let items = |key| {
        listed(class.text(key)?)
            .map(|(name, rest)| {
                let amount = rest
                    .split_once("Amount=")
                    .and_then(|(_, rest)| rest.split([',', ')']).next()?.parse::<f64>().ok())
                    .ok_or_else(|| format!("{} has no amount of {name}", class.name))?;
                let part = find(classes, name)?;
                Ok((name.to_owned(), part.shown(amount) * per_minute))
            })
            .collect::<Result<Vec<_>, String>>()
    };
    Ok(Some(GameRecipe {
        id: class.name.to_owned(),
        name: class.display_name()?,
        machine: maker.id.clone(),
        ingredients: items("mIngredients")?,
        products: items("mProduct")?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::testing::{DOCS, utf16};

    fn ids(recipes: &[GameRecipe]) -> Vec<&str> {
        recipes.iter().map(|recipe| recipe.id.as_str()).collect()
    }

    #[test]
    fn the_sample_is_understood() {
        let docs = parse(&utf16(DOCS)).unwrap();
        let Catalogue {
            parts,
            machines,
            recipes,
        } = &docs.catalogue;
        let parts: Vec<_> = parts.iter().map(|p| (&*p.name, &*p.category)).collect();
        // Not the building, which no recipe for a machine uses.
        assert_eq!(
            parts,
            [("Water", "Raw Resources"), ("Ice", "Standard Parts")]
        );
        let machines: Vec<_> = machines.iter().map(|m| (&*m.plural, m.megawatts)).collect();
        assert_eq!(machines, [("Pumps Mk.1", 20), ("Foundries", 16)]);
        // Standard before alternate, whichever comes first in the file.
        assert_eq!(
            ids(recipes),
            [
                "Build_Pump_C/Desc_Water_C",
                "Recipe_Ice_C",
                "Recipe_Alternate_Ice_C"
            ]
        );
        assert_eq!(recipes[0].products, [("Desc_Water_C".into(), 120.0)]);
        assert_eq!(recipes[1].ingredients, [("Desc_Water_C".into(), 30.0)]);
        assert_eq!(recipes[1].products, [("Desc_Ice_C".into(), 20.0)]);
        assert_eq!(recipes[2].name, "Cold Ice");
        assert_eq!(docs.textures["Build_Foundry_C"], "Machines/Foundry_512");
        assert_eq!(docs.textures["Desc_Ice_C"], "Parts/Ice_256");
    }

    #[test]
    fn utf8_is_understood_too() {
        for text in [DOCS.to_owned(), format!("\u{feff}{DOCS}")] {
            let docs = parse(text.as_bytes()).unwrap();
            assert_eq!(docs.catalogue.parts.len(), 2);
        }
    }

    #[test]
    fn a_file_that_makes_no_sense_is_refused() {
        let without = |text: &str, other: &str| {
            assert!(DOCS.contains(text));
            utf16(&DOCS.replacen(text, other, 1))
        };
        for (file, reason) in [
            (utf16("{"), "EOF"),
            (utf16("{}"), "isn't a list"),
            (utf16("[]"), "no parts"),
            (vec![0xff, 0xfe, 0, 0xd8], "surrogate"),
            (without("\"6.0\"", "\"0.0\""), "mManufactoringDuration"),
            (without("\"6.0\"", "\"soon\""), "soon"),
            (without("Amount=3000", "Amount=x"), "no amount"),
            (without("\"Desc_Ice_C\"", "\"Desc_Snow_C\""), "Desc_Ice_C"),
        ] {
            let Err(error) = parse(&file) else {
                panic!("expected “{reason}”");
            };
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn plurals() {
        for (one, many) in [
            ("Refinery", "Refineries"),
            ("Miner Mk.3", "Miners Mk.3"),
            ("Assembler", "Assemblers"),
            ("Tray", "Trays"),
        ] {
            assert_eq!(plural(one), many);
        }
    }
}
