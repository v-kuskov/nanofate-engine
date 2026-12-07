/// A detail-level threshold, as a percentage of screen height chosen by the
/// processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Threshold(u8);

impl Threshold {
    /// The lowest threshold, used when a name carries no suffix.
    pub const ZERO: Self = Self(0);

    /// Returns the threshold as a percentage of screen height.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl From<u8> for Threshold {
    fn from(value: u8) -> Self {
        Self(value)
    }
}
