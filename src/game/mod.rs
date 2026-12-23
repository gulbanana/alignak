//! Reads what an installed copy of Satisfactory says about itself.
//!
//! The names and numbers come from `CommunityResources/Docs`, which the game ships for tools like
//! this. The icons it mentions are in the game's own files under `FactoryGame/Content/Paks`.

mod docs;
mod pack;
#[cfg(test)]
pub mod testing;
mod texture;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::Png;
use crate::model::catalogue::Catalogue;
use crate::ui::icons::shrink;
use pack::Packs;

const DOCS: &str = "CommunityResources/Docs";
const PACKS: &str = "FactoryGame/Content/Paks";

/// Every language has the same facts. British and American names are the same too.
const LANGUAGE: &str = "en-US.json";

#[derive(Debug)]
pub struct Import {
    pub catalogue: Catalogue,
    /// Why some or all of the icons are missing.
    pub icon_problem: Option<String>,
}

/// Where the game is, if it is in one of the usual places.
pub fn find() -> Option<PathBuf> {
    let steam = "steamapps/common/Satisfactory";
    let places = if cfg!(windows) {
        vec![
            ("ProgramFiles(x86)", format!("Steam/{steam}")),
            ("ProgramFiles", "Epic Games/Satisfactory".into()),
        ]
    } else {
        // The game has no Mac version, but Steam's console can download the Windows one.
        let support = "Library/Application Support/Steam";
        let depot = "steamapps/content/app_526870/depot_526871";
        vec![
            ("HOME", format!("{support}/{steam}")),
            (
                "HOME",
                format!("{support}/Steam.AppBundle/Steam/Contents/MacOS/{depot}"),
            ),
        ]
    };
    places
        .into_iter()
        .filter_map(|(variable, path)| Some(Path::new(&env::var_os(variable)?).join(path)))
        .find(|folder| folder.join(DOCS).is_dir())
}

/// Reads the game in a folder, or in one that contains it. Slow, so not for the UI thread.
///
/// Errors are sentences to show the user.
pub fn read(chosen: &Path) -> Result<Import, String> {
    let game = chosen
        .ancestors()
        .find(|folder| folder.join(DOCS).is_dir())
        .ok_or("That isn't Satisfactory's folder: it has no CommunityResources/Docs in it.")?;
    let path = docs_file(&game.join(DOCS))?;
    let name = path.file_name().unwrap_or_default().display();
    let bytes = fs::read(&path).map_err(|error| format!("Couldn't read {name}: {error}."))?;
    let docs::Docs {
        mut catalogue,
        textures,
    } = docs::parse(&bytes).map_err(|error| format!("Couldn't understand {name}: {error}."))?;

    let packs = match Packs::open(&game.join(PACKS)) {
        Ok(packs) => packs,
        Err(error) => {
            return Ok(Import {
                catalogue,
                icon_problem: Some(format!("There are no icons, because {error}.")),
            });
        }
    };
    let mut failures = Vec::new();
    let mut load = |id: &str| {
        let texture = textures.get(id)?;
        icon(&packs, texture)
            .map_err(|error| failures.push(format!("{texture}: {error}")))
            .ok()
    };
    for part in &mut catalogue.parts {
        part.icon = load(&part.id);
    }
    for machine in &mut catalogue.machines {
        machine.icon = load(&machine.id);
    }
    let icon_problem = failures.first().map(|first| {
        let count = failures.len();
        format!("Icons that couldn't be read: {count}. The first was {first}.")
    });
    Ok(Import {
        catalogue,
        icon_problem,
    })
}

/// The file in our language, or whichever there is.
fn docs_file(folder: &Path) -> Result<PathBuf, String> {
    let preferred = folder.join(LANGUAGE);
    if preferred.is_file() {
        return Ok(preferred);
    }
    let files = fs::read_dir(folder).map_err(|error| format!("Couldn't read {DOCS}: {error}."))?;
    files
        .filter_map(|file| Some(file.ok()?.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .min()
        .ok_or_else(|| format!("There is no JSON file in {DOCS}."))
}

/// An icon by its path in the game, such as `FactoryGame/Resource/Parts/Wire/UI/Wire_256`.
fn icon(packs: &Packs, texture: &str) -> Result<Png, String> {
    let path = format!("FactoryGame/Content/{texture}");
    let asset = packs
        .read(&format!("{path}.uasset"))?
        .ok_or("it isn't in the game's files")?;
    let bulk = packs.read(&format!("{path}.ubulk"))?;
    let picture = texture::decode(&asset, bulk.as_deref())?;
    let png = rune::encode_png_rgba8(picture.width, picture.height, &picture.pixels);
    let png = png.and_then(|png| shrink(&png));
    Ok(png.map_err(|error| error.to_string())?.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Plan, SpecialOutput};
    use testing::Install;

    #[test]
    fn a_small_install_is_read_whole() {
        let install = Install::new("whole");
        // Any folder inside the game's will do.
        for folder in [&install.0, &install.0.join(DOCS), &install.0.join(PACKS)] {
            let import = read(folder).unwrap();
            assert_eq!(import.icon_problem, None);
            let icons = import.catalogue.parts.iter().map(|part| part.icon.clone());
            for (icon, colour) in icons.zip([testing::RED, testing::BLUE]) {
                let expected = crate::ui::testing::picture(8, 8, colour);
                assert_eq!(icon.as_deref(), Some(&expected[..]));
            }
        }
    }

    #[test]
    fn icons_are_optional() {
        let install = Install::new("optional");
        let utoc = install.0.join(PACKS).join("FactoryGame-Windows.utoc");
        let whole = fs::read(&utoc).unwrap();
        let mut encrypted = whole.clone();
        encrypted[0x50] |= 2;
        let mut newer = whole.clone();
        newer[16] = 99;
        for (contents, reason) in [
            (&b"nonsense"[..], "aren't a container"),
            (&whole[..whole.len() / 2], "cut short"),
            (&encrypted, "encrypted"),
            (&newer, "version 99"),
        ] {
            fs::write(&utoc, contents).unwrap();
            let import = read(&install.0).unwrap();
            assert_eq!(import.catalogue.parts.len(), 2);
            assert!(import.catalogue.parts.iter().all(|p| p.icon.is_none()));
            let problem = import.icon_problem.unwrap();
            assert!(problem.contains(reason), "{problem}");
        }
        fs::remove_dir_all(install.0.join(PACKS)).unwrap();
        assert!(read(&install.0).unwrap().icon_problem.is_some());
    }

    #[test]
    fn some_other_folder_is_refused() {
        let error = read(&env::temp_dir()).unwrap_err();
        assert!(error.contains("isn't Satisfactory's folder"), "{error}");
        let install = Install::new("bad");
        fs::write(install.0.join(DOCS).join(LANGUAGE), "[]").unwrap();
        assert!(read(&install.0).unwrap_err().contains(LANGUAGE));
    }

    /// The game itself, which is only on some machines. Run it after a game update:
    /// `cargo test --release -- --ignored`, with `SATISFACTORY` set if it isn't where Steam puts it.
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_game_is_read_whole() {
        let folder = env::var_os("SATISFACTORY").map(PathBuf::from);
        let import = read(&folder.or_else(find).expect("the game's folder")).unwrap();
        assert_eq!(import.icon_problem, None);
        let Catalogue {
            parts, machines, ..
        } = &import.catalogue;
        assert!(parts.iter().all(|part| part.icon.is_some()));
        assert!(machines.iter().all(|machine| machine.icon.is_some()));
        if let Some(folder) = env::var_os("ALIGNAK_ICONS") {
            for part in parts {
                let path = Path::new(&folder).join(format!("{}.png", part.id));
                fs::write(path, part.icon.as_deref().unwrap()).unwrap();
            }
            for machine in machines {
                let path = Path::new(&folder).join(format!("{}.png", machine.id));
                fs::write(path, machine.icon.as_deref().unwrap()).unwrap();
            }
        }
    }

    /// The copy of the docs in this repository, without the rest of the game.
    #[test]
    fn the_real_docs_make_a_plan() {
        let import = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("data")).unwrap();
        let mut plan = Plan::default();
        let mut id = 0;
        let edits = import.catalogue.edits(&plan, || {
            id += 1;
            uuid::Uuid::from_u128(id)
        });
        for edit in edits {
            let label = format!("{edit:?}");
            plan.apply(edit).expect(&label);
        }
        assert_eq!(plan.recipes.len(), import.catalogue.recipes.len());
        let missing = |recipe: &&crate::model::Recipe| {
            recipe.machine.is_none() || recipe.items.values().any(|item| item.part.is_none())
        };
        assert_eq!(plan.recipes.values().find(missing), None);

        let shown = |name: &str| {
            let recipe = plan.recipes.values().find(|r| r.name == name).expect(name);
            let machine = &plan.machines[&recipe.machine.unwrap()];
            let items: Vec<_> = recipe
                .items
                .values()
                .map(|item| (item.rate, plan.parts[&item.part.unwrap()].name.as_str()))
                .collect();
            (machine.name.as_str(), machine.megawatts, items)
        };
        // Checked against what the game shows.
        for (name, machine, megawatts, items) in [
            (
                "Iron Plate",
                "Constructor",
                4,
                &[(30.0, "Iron Ingot"), (20.0, "Iron Plate")][..],
            ),
            (
                "Plastic",
                "Refinery",
                30,
                &[
                    (30.0, "Crude Oil"),
                    (20.0, "Plastic"),
                    (10.0, "Heavy Oil Residue"),
                ],
            ),
            (
                "Bolted Frame",
                "Assembler",
                15,
                &[
                    (7.5, "Reinforced Iron Plate"),
                    (140.0, "Screws"),
                    (5.0, "Modular Frame"),
                ],
            ),
            (
                "Iron Ore (Miner Mk.2)",
                "Miner Mk.2",
                15,
                &[(120.0, "Iron Ore")],
            ),
            (
                "Crude Oil (Oil Extractor)",
                "Oil Extractor",
                40,
                &[(120.0, "Crude Oil")],
            ),
            (
                "Coal-Powered Generator (Coal)",
                "Coal-Powered Generator",
                -75,
                &[(15.0, "Coal"), (45.0, "Water")],
            ),
            (
                "Fuel-Powered Generator (Fuel)",
                "Fuel-Powered Generator",
                -250,
                &[(20.0, "Fuel")],
            ),
            (
                "Nuclear Power Plant (Uranium Fuel Rod)",
                "Nuclear Power Plant",
                -2500,
                &[
                    (0.2, "Uranium Fuel Rod"),
                    (240.0, "Water"),
                    (10.0, "Uranium Waste"),
                ],
            ),
            ("Geothermal Generator", "Geothermal Generator", -200, &[]),
        ] {
            assert_eq!(shown(name), (machine, megawatts, items.to_vec()), "{name}");
        }
        let sink = plan.machines.values().find(|m| m.name == "AWESOME Sink");
        assert_eq!(sink.unwrap().special_output, Some(SpecialOutput::Coupons));
    }
}
