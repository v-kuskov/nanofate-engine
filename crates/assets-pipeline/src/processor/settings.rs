//! The Processor Settings of each processor: their fields, the default of each
//! field, and the fields that nothing defaults.

use std::collections::BTreeMap;

use thiserror::Error;

use super::{GeometrySettings, ImageSettings, OpusSettings, PcmSettings, ShaderSettings};

/// The kind of value that one Processor Settings field holds.
///
/// An editor draws a form from the kind alone: a switch for a yes or no value, a
/// number field for a number, a list for a choice, and a table of names to
/// values for a table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    /// A yes or no value.
    Bool,
    /// A decimal number from `min` through `max`.
    Float {
        /// The smallest value the field holds.
        min: f64,
        /// The largest value the field holds.
        max: f64,
    },
    /// A whole number from `min` through `max`.
    Integer {
        /// The smallest value the field holds.
        min: i64,
        /// The largest value the field holds.
        max: i64,
    },
    /// One name of the closed set the field lists.
    Choice(&'static [&'static str]),
    /// A table that maps names to a value, or to no value.
    Table,
}

impl FieldKind {
    /// Returns the text that names this kind to a reader of an error.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Bool => "a yes or no value",
            Self::Float { .. } => "a decimal number",
            Self::Integer { .. } => "a whole number",
            Self::Choice(_) => "one of the choices it lists",
            Self::Table => "a table of names to values",
        }
    }
}

/// The value that one Processor Settings field holds when nothing sets it.
///
/// A field that has no sensible default holds no value of this type, so it is
/// required and a source must set it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldDefault {
    /// The field holds this yes or no value.
    Bool(bool),
    /// The field holds this decimal number.
    Float(f64),
    /// The field holds this whole number.
    Integer(i64),
    /// The field holds this name of its closed set.
    Choice(&'static str),
    /// The field holds an empty table.
    Table,
}

/// One field of one Processor Settings type, as an editor reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldDescriptor {
    key: &'static str,
    kind: FieldKind,
    default: Option<FieldDefault>,
}

impl FieldDescriptor {
    /// Creates the descriptor of one field.
    ///
    /// `default` is `None` when the field is required.
    #[must_use]
    pub const fn new(key: &'static str, kind: FieldKind, default: Option<FieldDefault>) -> Self {
        Self { key, kind, default }
    }

    /// Returns the key that a Content Config names this field by.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// Returns the kind of value this field holds.
    #[must_use]
    pub const fn kind(&self) -> FieldKind {
        self.kind
    }

    /// Returns the value this field holds when nothing sets it, or `None` when
    /// the field is required.
    #[must_use]
    pub const fn default(&self) -> Option<FieldDefault> {
        self.default
    }

    /// Returns whether the field has no default, so a source that resolves it
    /// must set it.
    #[must_use]
    pub const fn is_required(&self) -> bool {
        self.default.is_none()
    }
}

/// One value that a Content Config gives to one Processor Settings field.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    /// A yes or no value.
    Bool(bool),
    /// A decimal number.
    Float(f64),
    /// A whole number.
    Integer(i64),
    /// A name, which a choice field matches against its closed set.
    Text(String),
    /// A table that maps names to a value, or to no value.
    Table(BTreeMap<String, Option<String>>),
}

impl SettingValue {
    /// Returns this value as a yes or no value.
    pub(crate) fn into_bool(self, key: &str) -> Result<bool, SettingsError> {
        match self {
            Self::Bool(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(key, FieldKind::Bool, &other)),
        }
    }

    /// Returns this value as a decimal number from `min` through `max`.
    pub(crate) fn into_float(self, key: &str, min: f64, max: f64) -> Result<f64, SettingsError> {
        match self {
            Self::Float(value) if (min..=max).contains(&value) => Ok(value),
            Self::Float(_) => Err(SettingsError::out_of_range(key)),
            other => Err(SettingsError::wrong_kind(
                key,
                FieldKind::Float { min, max },
                &other,
            )),
        }
    }

    /// Returns this value as a whole number from `min` through `max`.
    pub(crate) fn into_integer(self, key: &str, min: i64, max: i64) -> Result<i64, SettingsError> {
        match self {
            Self::Integer(value) if (min..=max).contains(&value) => Ok(value),
            Self::Integer(_) => Err(SettingsError::out_of_range(key)),
            other => Err(SettingsError::wrong_kind(
                key,
                FieldKind::Integer { min, max },
                &other,
            )),
        }
    }

    /// Returns this value as a name.
    pub(crate) fn into_text(self, key: &str) -> Result<String, SettingsError> {
        match self {
            Self::Text(value) => Ok(value),
            other => Err(SettingsError::WrongKind {
                key: key.to_owned(),
                expected: "a name",
                found: other.label(),
            }),
        }
    }

    /// Returns this value as a table of names to values.
    pub(crate) fn into_table(
        self,
        key: &str,
    ) -> Result<BTreeMap<String, Option<String>>, SettingsError> {
        match self {
            Self::Table(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(key, FieldKind::Table, &other)),
        }
    }

    /// Returns the text that names this kind to a reader of an error.
    fn label(&self) -> &'static str {
        match self {
            Self::Bool(_) => "a yes or no value",
            Self::Float(_) => "a decimal number",
            Self::Integer(_) => "a whole number",
            Self::Text(_) => "a name",
            Self::Table(_) => "a table of names to values",
        }
    }
}

/// A reason one Processor Settings key did not take a value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SettingsError {
    /// The Processor Settings hold no field of that key.
    #[error("the settings hold no field named {key}")]
    UnknownField {
        /// The key that the settings hold no field of.
        key: String,
    },
    /// The value is of another kind than the field holds.
    #[error("the field {key} holds {expected}, not {found}")]
    WrongKind {
        /// The key of the field.
        key: String,
        /// The kind of value that the field holds.
        expected: &'static str,
        /// The kind of value that the settings were given.
        found: &'static str,
    },
    /// The value is not one of the names of the closed set of the field.
    #[error("the field {key} holds one of {}, not {value}", .choices.join(", "))]
    UnknownChoice {
        /// The key of the field.
        key: String,
        /// The names of the closed set that the field holds.
        choices: &'static [&'static str],
        /// The name that the settings were given.
        value: String,
    },
    /// The value lies outside the range of the field.
    #[error("the field {key} holds a value outside its range")]
    OutOfRange {
        /// The key of the field.
        key: String,
    },
    /// A required field holds no value, so nothing can build the processor.
    #[error("the field {key} is required and holds no value")]
    MissingField {
        /// The key of the field.
        key: &'static str,
    },
    /// The settings belong to another processor than the one that was asked.
    #[error("the settings belong to the {found} processor, not to the {expected} processor")]
    WrongProcessor {
        /// The name of the processor that was asked for.
        expected: &'static str,
        /// The name of the processor that the settings belong to.
        found: &'static str,
    },
}

impl SettingsError {
    /// Returns the error of a key that the settings hold no field of.
    pub(crate) fn unknown(key: &str) -> Self {
        Self::UnknownField {
            key: key.to_owned(),
        }
    }

    /// Returns the error of a value of another kind than the field holds.
    pub(crate) fn wrong_kind(key: &str, expected: FieldKind, found: &SettingValue) -> Self {
        Self::WrongKind {
            key: key.to_owned(),
            expected: expected.label(),
            found: found.label(),
        }
    }

    /// Returns the error of a name outside the closed set of the field.
    pub(crate) fn unknown_choice(
        key: &str,
        choices: &'static [&'static str],
        value: String,
    ) -> Self {
        Self::UnknownChoice {
            key: key.to_owned(),
            choices,
            value,
        }
    }

    /// Returns the error of a value outside the range of the field.
    pub(crate) fn out_of_range(key: &str) -> Self {
        Self::OutOfRange {
            key: key.to_owned(),
        }
    }
}

/// The Processor Settings of one processor.
#[derive(Debug, Clone, PartialEq)]
pub enum ProcessorSettings {
    /// The settings of the image processor.
    Image(ImageSettings),
    /// The settings of the geometry processor.
    Geometry(GeometrySettings),
    /// The settings of the shader processor.
    Shader(ShaderSettings),
    /// The settings of the Opus processor.
    Opus(OpusSettings),
    /// The settings of the PCM processor.
    Pcm(PcmSettings),
}

impl ProcessorSettings {
    /// Returns the name of the processor that these settings belong to.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Image(_) => ImageSettings::NAME,
            Self::Geometry(_) => GeometrySettings::NAME,
            Self::Shader(_) => ShaderSettings::NAME,
            Self::Opus(_) => OpusSettings::NAME,
            Self::Pcm(_) => PcmSettings::NAME,
        }
    }

    /// Applies one key of the Processor Settings of the processor that these
    /// settings belong to.
    ///
    /// # Errors
    ///
    /// Returns the error of the field of `key`, as the settings type of the
    /// processor declares it.
    pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        match self {
            Self::Image(settings) => settings.apply(key, value),
            Self::Geometry(settings) => settings.apply(key, value),
            Self::Shader(settings) => settings.apply(key, value),
            Self::Opus(settings) => settings.apply(key, value),
            Self::Pcm(settings) => settings.apply(key, value),
        }
    }
}
