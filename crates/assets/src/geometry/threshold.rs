/// A detail-level threshold, as a percentage of screen height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Threshold(u8);

impl Threshold {
    /// The lowest threshold, used when a name carries no suffix.
    pub const ZERO: Self = Self(0);

    /// Returns the threshold of `value` per cent, or `None` above 100.
    #[must_use]
    pub fn new(value: u8) -> Option<Self> {
        (value <= 100).then_some(Self(value))
    }

    /// Returns the threshold as a percentage of screen height.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}
