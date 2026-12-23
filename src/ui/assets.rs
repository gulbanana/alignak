//! The images that ship with the app, embedded in the binary.

pub const FACILITIES: &[u8] = include_bytes!("../../assets/Facilities.png");
pub const RECIPES: &[u8] = include_bytes!("../../assets/Recipes.png");
pub const PARTS: &[u8] = include_bytes!("../../assets/Parts.png");
pub const MACHINES: &[u8] = include_bytes!("../../assets/Machines.png");
pub const STATISTICS: &[u8] = include_bytes!("../../assets/Statistics.png");
pub const CROSS: &[u8] = include_bytes!("../../assets/Icon_Cross.png");
pub const POWER: &[u8] = include_bytes!("../../assets/ResIcon_Power.png");
pub const TRANSPORT: &[u8] = include_bytes!("../../assets/ResIcon_Transport.png");
pub const COUPON: &[u8] = include_bytes!("../../assets/FICSIT_Coupon.png");
pub const AMPLIFIER: &[u8] = include_bytes!("../../assets/Production_amplifier.png");

pub const ALL: [&[u8]; 10] = [
    FACILITIES, RECIPES, PARTS, MACHINES, STATISTICS, CROSS, POWER, TRANSPORT, COUPON, AMPLIFIER,
];
