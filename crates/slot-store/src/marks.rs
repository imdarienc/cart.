/// What has happened to a cart that its front shows. The App fills this in from the settings and
/// the play history, so two carts that would be drawn differently are never equal.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Marks {
    /// Whether a ROM hack is to be drawn as a bootleg.
    pub bootlegs: bool,
    /// The gold sticker.
    pub beaten: bool,
    /// How worn it is, from 0 for new to `WEAR_MAX`.
    pub wear: u8,
    /// The deaths written on the tape, on a hack that can count them.
    pub deaths: Option<u32>,
}

pub const WEAR_MAX: u8 = 5;
