//! Decoded pictures: the plan's, and the ones that ship with the app.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use rune::task::{self, Reply};
use rune::{Image, ImageCache, ImageError, ImageLimits, Waker};

use super::assets::Asset;
use crate::model::edit::Record;
use crate::model::query::Icon;
use crate::model::{Plan, Png, SpecialOutput};

/// The most pixels an icon has on either side.
pub const ICON_SIDE: u32 = 128;

/// Holds a handle to every picture, because Rune drops the pixels once nothing does.
///
/// Empty until [`Icons::start`], since decoding needs the window's waker.
#[derive(Default)]
pub struct Icons {
    cache: Option<ImageCache>,
    assets: BTreeMap<Asset, Image>,
    pictures: BTreeMap<Record, Image>,
    /// Files being read, by the part or machine each is for. Picking again drops the older one.
    imports: BTreeMap<Record, Reply<Result<Png, String>>>,
    waker: Option<Waker>,
}

impl Icons {
    pub fn start(&mut self, waker: Waker, plan: &Plan) {
        let cache = ImageCache::new(waker.clone());
        self.waker = Some(waker);
        self.assets = Asset::ALL
            .into_iter()
            .map(|asset| (asset, cache.load(asset.png())))
            .collect();
        self.cache = Some(cache);
        let parts = plan.parts.keys().map(|&id| Record::Part(id));
        let machines = plan.machines.keys().map(|&id| Record::Machine(id));
        self.refresh(plan, parts.chain(machines));
    }

    /// Reloads the pictures of whichever records are parts or machines. The cache recognises
    /// bytes it has already decoded, so an unchanged picture costs nothing.
    pub fn refresh(&mut self, plan: &Plan, records: impl Iterator<Item = Record>) {
        let Some(cache) = &self.cache else { return };
        for record in records {
            let png = match record {
                Record::Part(id) => plan.parts.get(&id).and_then(|part| part.icon.clone()),
                Record::Machine(id) => plan.machines.get(&id).and_then(|m| m.icon.clone()),
                _ => continue,
            };
            match png {
                Some(png) => self.pictures.insert(record, cache.load(png)),
                None => self.pictures.remove(&record),
            };
        }
    }

    /// Starts turning a file into an icon in the background.
    pub fn import(&mut self, record: Record, path: PathBuf) -> io::Result<()> {
        let reply = task::spawn_reply("import icon", self.waker.clone(), move || read(&path))?;
        self.imports.insert(record, reply);
        Ok(())
    }

    #[cfg(test)]
    pub fn importing(&self) -> bool {
        !self.imports.is_empty()
    }

    /// The imports that have finished since the last call.
    pub fn imported(&mut self) -> Vec<(Record, Result<Png, String>)> {
        self.imports
            .extract_if(.., |_, reply| !reply.is_pending())
            .filter_map(|(record, mut reply)| {
                let result = reply.take()?.map_err(|error| error.to_string());
                Some((record, result.flatten()))
            })
            .collect()
    }

    pub fn asset(&self, asset: Asset) -> Option<&Image> {
        self.assets.get(&asset)
    }

    /// The picture for a row or dropdown: a cross where the part or machine has none.
    pub fn get(&self, icon: Icon) -> Option<&Image> {
        let own = match icon {
            Icon::Part(id) => self.pictures.get(&Record::Part(id)),
            Icon::Machine(id) => self.pictures.get(&Record::Machine(id)),
            Icon::Special(SpecialOutput::Power) => self.asset(Asset::Power),
            Icon::Special(SpecialOutput::Transport) => self.asset(Asset::Transport),
            Icon::Special(SpecialOutput::Coupons) => self.asset(Asset::Coupon),
            Icon::Cross => None,
        };
        own.or_else(|| self.asset(Asset::Cross))
    }
}

fn read(path: &Path) -> Result<Png, String> {
    let name = path.file_name().unwrap_or_default().display();
    let bytes = std::fs::read(path).map_err(|error| format!("Couldn't read {name}: {error}."))?;
    let png =
        shrink(&bytes).map_err(|error| format!("Couldn't use {name} as an icon: {error}."))?;
    Ok(png.into())
}

/// Any picture Rune can decode, as a PNG that fits an icon. Small ones stay as they are.
pub fn shrink(picture: &[u8]) -> Result<Vec<u8>, ImageError> {
    let (width, height, pixels) =
        rune::raster_rgba_contain(picture, ICON_SIDE, ICON_SIDE, ImageLimits::new())?;
    rune::encode_png_rgba8(width, height, &pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::picture;

    /// The size and first pixel of a PNG.
    fn look(png: &[u8]) -> (u32, u32, [u8; 4]) {
        let (width, height, pixels) =
            rune::raster_rgba_contain(png, 4096, 4096, ImageLimits::new()).unwrap();
        (width, height, *pixels.first_chunk().unwrap())
    }

    #[test]
    fn pictures_shrink_to_fit_but_never_grow() {
        let red = [200, 0, 0, 255];
        for (from, to) in [
            ((512, 512), (128, 128)),
            ((400, 200), (128, 64)),
            ((200, 400), (64, 128)),
            ((4000, 1), (128, 1)),
            ((128, 128), (128, 128)),
            ((40, 20), (40, 20)),
        ] {
            let icon = shrink(&picture(from.0, from.1, red)).unwrap();
            assert_eq!(look(&icon), (to.0, to.1, red), "{from:?}");
        }
    }

    #[test]
    fn transparent_pixels_lend_no_colour() {
        // Every other column is green, but can't be seen.
        let pixels = [[200, 0, 0, 255], [0, 255, 0, 0]]
            .concat()
            .repeat(128 * 256);
        let icon = shrink(&rune::encode_png_rgba8(256, 256, &pixels).unwrap()).unwrap();
        let (width, height, [red, green, blue, alpha]) = look(&icon);
        assert_eq!((width, height, green, blue), (128, 128, 0, 0));
        assert!(red.abs_diff(200) <= 1 && alpha.abs_diff(128) <= 1);
    }

    #[test]
    fn jpegs_become_pngs() {
        let icon = shrink(include_bytes!("testdata/grey-3x2.jpg")).unwrap();
        assert!(icon.starts_with(b"\x89PNG"));
        assert_eq!(look(&icon), (3, 2, [128, 128, 128, 255]));
    }

    #[test]
    fn anything_else_is_refused() {
        let mut cut_short = picture(300, 300, [9, 9, 9, 255]);
        cut_short.truncate(cut_short.len() / 2);
        for file in [
            &b""[..],
            b"notes",
            b"\x89PNG\r\n\x1a\n",
            b"<svg/>",
            &cut_short,
        ] {
            assert!(shrink(file).is_err());
        }
    }
}
