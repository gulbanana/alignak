//! Gives the Windows executable its icon, version and manifest. Does nothing for other systems.

use std::path::Path;

use rune_update::win_install::resources::{Resources, embed};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = Path::new("packaging/alignak.ico");
    let manifest = Path::new("packaging/alignak.manifest");
    let resources = Resources::new(icon, manifest, "alignak.exe", env!("CARGO_PKG_VERSION"))
        .names("Alignak", "Alignak", "");
    if let Err(error) = embed(&resources) {
        panic!("{error}");
    }
}
