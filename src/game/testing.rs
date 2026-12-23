//! A handwritten game, small enough to read, in the formats of the real one.

use std::fs;
use std::path::PathBuf;

/// Two parts, two machines, and a standard and an alternate recipe. A building has a recipe too.
pub const DOCS: &str = r#"[
{"NativeClass": "/Script/CoreUObject.Class'/Script/FactoryGame.FGRecipe'", "Classes": [
  {"ClassName": "Recipe_Alternate_Ice_C", "mDisplayName": "Alternate: Cold Ice",
   "mIngredients": "((ItemClass=\"/Script/Engine.BlueprintGeneratedClass'/Game/Parts/Desc_Water.Desc_Water_C'\",Amount=1000))",
   "mProduct": "((ItemClass=\"/Script/Engine.BlueprintGeneratedClass'/Game/Parts/Desc_Ice.Desc_Ice_C'\",Amount=1))",
   "mManufactoringDuration": "60.0", "mGameplayTags": "()",
   "mProducedIn": "(\"/Game/Machines/Build_Foundry.Build_Foundry_C\")"},
  {"ClassName": "Recipe_Ice_C", "mDisplayName": "Ice",
   "mIngredients": "((ItemClass=\"/Script/Engine.BlueprintGeneratedClass'/Game/Parts/Desc_Water.Desc_Water_C'\",Amount=3000))",
   "mProduct": "((ItemClass=\"/Script/Engine.BlueprintGeneratedClass'/Game/Parts/Desc_Ice.Desc_Ice_C'\",Amount=2))",
   "mManufactoringDuration": "6.0", "mGameplayTags": "()",
   "mProducedIn": "(\"/Game/WorkBench/BP_WorkBench.BP_WorkBench_C\",\"/Game/Machines/Build_Foundry.Build_Foundry_C\")"},
  {"ClassName": "Recipe_Foundry_C", "mDisplayName": "Foundry",
   "mIngredients": "((ItemClass=\"/Script/Engine.BlueprintGeneratedClass'/Game/Parts/Desc_Ice.Desc_Ice_C'\",Amount=2))",
   "mProduct": "((ItemClass=\"/Script/Engine.BlueprintGeneratedClass'/Game/Machines/Desc_Foundry.Desc_Foundry_C'\",Amount=1))",
   "mManufactoringDuration": "1.0", "mGameplayTags": "()",
   "mProducedIn": "(\"/Game/BuildGun/BP_BuildGun.BP_BuildGun_C\")"}
]},
{"NativeClass": "/Script/CoreUObject.Class'/Script/FactoryGame.FGResourceDescriptor'", "Classes": [
  {"ClassName": "Desc_Water_C", "mDisplayName": "Water", "mForm": "RF_LIQUID",
   "mPersistentBigIcon": "Texture2D /Game/Parts/Water_256.Water_256"}
]},
{"NativeClass": "/Script/CoreUObject.Class'/Script/FactoryGame.FGItemDescriptor'", "Classes": [
  {"ClassName": "Desc_Ice_C", "mDisplayName": "Ice", "mForm": "RF_SOLID",
   "mPersistentBigIcon": "Texture2D /Game/Parts/Ice_256.Ice_256"}
]},
{"NativeClass": "/Script/CoreUObject.Class'/Script/FactoryGame.FGBuildingDescriptor'", "Classes": [
  {"ClassName": "Desc_Pump_C", "mDisplayName": "",
   "mPersistentBigIcon": "Texture2D /Game/Parts/Water_256.Water_256"},
  {"ClassName": "Desc_Foundry_C", "mDisplayName": "",
   "mPersistentBigIcon": "Texture2D /Game/Machines/Foundry_512.Foundry_512"}
]},
{"NativeClass": "/Script/CoreUObject.Class'/Script/FactoryGame.FGBuildableWaterPump'", "Classes": [
  {"ClassName": "Build_Pump_C", "mDisplayName": "Pump Mk.1", "mPowerConsumption": "20.0",
   "mExtractCycleTime": "1.0", "mItemsPerCycle": "2000", "mOnlyAllowCertainResources": "True",
   "mAllowedResources": "(\"/Script/Engine.BlueprintGeneratedClass'/Game/Parts/Desc_Water.Desc_Water_C'\")"}
]},
{"NativeClass": "/Script/CoreUObject.Class'/Script/FactoryGame.FGBuildableManufacturer'", "Classes": [
  {"ClassName": "Build_Foundry_C", "mDisplayName": "Foundry", "mPowerConsumption": "16.0",
   "mManufacturingSpeed": "1.0"}
]}
]"#;

pub const RED: [u8; 4] = [255, 0, 0, 255];
pub const BLUE: [u8; 4] = [0, 0, 255, 255];

/// Text as the game writes it.
pub fn utf16(text: &str) -> Vec<u8> {
    let units = "\u{feff}".encode_utf16().chain(text.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

fn numbers(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
}

fn string(text: &str) -> Vec<u8> {
    let length = numbers(&[text.len() as u32 + 1]);
    [&length, text.as_bytes(), b"\0"].concat()
}

/// A texture of eight by eight, after the list of names that every asset starts with.
pub fn texture_asset(format: &str, inline: Option<&[u8]>) -> Vec<u8> {
    [
        &format!("Texture2D{format}Icon").into_bytes()[..],
        &[7; 40],
        &numbers(&[8, 8, 1]),
        &string(format),
        &numbers(&[0, 1, 0]),
        inline.unwrap_or_default(),
        &numbers(&[8, 8, 1]),
        &[0; 8],
    ]
    .concat()
}

/// Uncompressed, with its pixels inside.
pub fn red_asset() -> Vec<u8> {
    texture_asset("PF_B8G8R8A8", Some(&[0, 0, 255, 255].repeat(64)))
}

/// The pixels of a texture in blocks: opaque, then two copies of a colour, then which to use.
pub fn blue_bulk() -> Vec<u8> {
    let opaque = [255, 255, 0, 0, 0, 0, 0, 0];
    let blue = [0x1f, 0, 0x1f, 0, 0, 0, 0, 0];
    [opaque, blue].concat().repeat(4)
}

/// A container of uncompressed files, all in one folder.
fn container(folder: &str, files: &[(&str, Vec<u8>)]) -> (Vec<u8>, Vec<u8>) {
    const NONE: u32 = u32::MAX;
    const BLOCK: usize = 0x10000;
    let count = files.len() as u32;
    let mut names = vec![folder];
    let (mut ids, mut chunks, mut blocks) = (Vec::new(), Vec::new(), Vec::new());
    let (mut entries, mut contents) = (Vec::new(), Vec::new());
    for (n, (name, content)) in files.iter().enumerate() {
        let next = if n + 1 < files.len() {
            n as u32 + 1
        } else {
            NONE
        };
        entries.extend([names.len() as u32, next, n as u32]);
        names.push(name);
        ids.extend([n as u8; 12]);
        chunks.extend(&((n * BLOCK) as u64).to_be_bytes()[3..]);
        chunks.extend(&(content.len() as u64).to_be_bytes()[3..]);
        blocks.extend(&(contents.len() as u64).to_le_bytes()[..5]);
        blocks.extend(&(content.len() as u32).to_le_bytes()[..3]);
        blocks.extend(&(content.len() as u32).to_le_bytes()[..3]);
        blocks.push(0);
        contents.extend(content);
    }
    let index = [
        string("../../../"),
        // The root, then the folder.
        numbers(&[2, NONE, 1, NONE, NONE, 0, NONE, NONE, 0, count]),
        numbers(&entries),
        numbers(&[names.len() as u32]),
        names.iter().flat_map(|name| string(name)).collect(),
    ]
    .concat();
    let method = [&b"Oodle"[..], &[0; 27]].concat();
    let mut header = b"-==--==--==--==-".to_vec();
    let block = BLOCK as u32;
    header.extend(numbers(&[8, 144, count, count, 12, 1, 32, block]));
    header.extend(numbers(&[index.len() as u32, 1]));
    header.extend([0; 24]);
    header.extend(numbers(&[8]));
    header.resize(144, 0);
    let toc = [header, ids, chunks, blocks, method, index].concat();
    (toc, contents)
}

/// A game's folder, deleted afterwards.
pub struct Install(pub PathBuf);

impl Install {
    pub fn new(test: &str) -> Self {
        let name = format!("alignak-game-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let docs = folder.join(super::DOCS);
        fs::create_dir_all(&docs).unwrap();
        fs::write(docs.join(super::LANGUAGE), utf16(DOCS)).unwrap();

        // Paths differ in case between the two, as some do in the game.
        let files = [
            ("parts/Water_256.uasset", red_asset()),
            ("Parts/Ice_256.uasset", texture_asset("PF_DXT5", None)),
            ("Parts/Ice_256.ubulk", blue_bulk()),
            ("Machines/Foundry_512.uasset", red_asset()),
        ];
        let (toc, contents) = container("FactoryGame/Content", &files);
        let packs = folder.join(super::PACKS);
        fs::create_dir_all(&packs).unwrap();
        fs::write(packs.join("FactoryGame-Windows.utoc"), toc).unwrap();
        fs::write(packs.join("FactoryGame-Windows.ucas"), contents).unwrap();
        Self(folder)
    }
}

impl Drop for Install {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
