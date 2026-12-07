use speedy::{Context, Readable, Reader, Writable, Writer};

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

impl<'a, C: Context> Readable<'a, C> for Threshold {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let value: u8 = reader.read_value()?;
        Ok(Self(value))
    }
}

impl<C: Context> Writable<C> for Threshold {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_value(&self.0)
    }
}
