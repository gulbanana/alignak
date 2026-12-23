//! The images that ship with the app, embedded in the binary.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asset {
    Facilities,
    Recipes,
    Parts,
    Machines,
    Statistics,
    Cross,
    Power,
    Transport,
    Coupon,
    Amplifier,
}

impl Asset {
    pub const ALL: [Self; 10] = [
        Self::Facilities,
        Self::Recipes,
        Self::Parts,
        Self::Machines,
        Self::Statistics,
        Self::Cross,
        Self::Power,
        Self::Transport,
        Self::Coupon,
        Self::Amplifier,
    ];

    pub fn png(self) -> &'static [u8] {
        match self {
            Self::Facilities => include_bytes!("../../assets/Facilities.png"),
            Self::Recipes => include_bytes!("../../assets/Recipes.png"),
            Self::Parts => include_bytes!("../../assets/Parts.png"),
            Self::Machines => include_bytes!("../../assets/Machines.png"),
            Self::Statistics => include_bytes!("../../assets/Statistics.png"),
            Self::Cross => include_bytes!("../../assets/Icon_Cross.png"),
            Self::Power => include_bytes!("../../assets/ResIcon_Power.png"),
            Self::Transport => include_bytes!("../../assets/ResIcon_Transport.png"),
            Self::Coupon => include_bytes!("../../assets/FICSIT_Coupon.png"),
            Self::Amplifier => include_bytes!("../../assets/Production_amplifier.png"),
        }
    }
}
