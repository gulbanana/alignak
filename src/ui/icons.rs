//! Decoded pictures: the plan's, and the ones that ship with the app.

use std::collections::BTreeMap;

use rune::{Image, ImageCache, Waker};

use super::assets::Asset;
use crate::model::edit::Record;
use crate::model::query::Icon;
use crate::model::{Plan, SpecialOutput};

/// Holds a handle to every picture, because Rune drops the pixels once nothing does.
///
/// Empty until [`Icons::start`], since decoding needs the window's waker.
#[derive(Default)]
pub struct Icons {
    cache: Option<ImageCache>,
    assets: BTreeMap<Asset, Image>,
    pictures: BTreeMap<Record, Image>,
}

impl Icons {
    pub fn start(&mut self, waker: Waker, plan: &Plan) {
        let cache = ImageCache::new(waker);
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
