//! The Processor Settings of each processor: their fields, the default of each
//! field, and the fields that nothing defaults.

use std::collections::BTreeMap;

use thiserror::Error;

use super::{
    ImageSettings, ModelCollectionSettings, ModelSettings, OpusSettings, PcmSettings,
    ShaderSettings,
};

/// Declares one Processor Settings type from one table of its fields.
///
/// A field is declared once, as `name as "key": kind { .. } as Type = default`,
/// and every part in `as` is optional. The declaration gives the name of the
/// field, the kind of value it holds, the domain type it holds where the kind
/// leaves that open, and the value it holds when nothing sets it, or `required`
/// when nothing can. The macro generates the struct, the name that a Content
/// Config selects the processor by, one [`FieldDescriptor`] per field, the
/// [`Default`] impl, the `apply` that sets one field by its key, and the
/// `canonical` that renders every field of the settings.
///
/// The key of a field is the name of the field, so a key cannot drift from the
/// field it names. A field whose key is another word names that key with `as`,
/// as in `audio_quality as "quality"`. The default of a field is read through
/// [`SettingField`], so the default that an editor shows and the default that the
/// settings hold cannot disagree. The kinds are:
///
/// - `bool`, a yes or no value, which the field holds as a `bool`.
/// - `float { min, max }`, a decimal number from `min` through `max`, which the
///   field holds as an `f32`.
/// - `integer { min, max } as Type`, a whole number from `min` through `max`,
///   which the field holds as the domain type `Type`.
/// - `choice { names } as Type`, one name of the closed set that `names` holds,
///   which the field holds as the domain type `Type`.
/// - `table`, a table that maps names to a value, or to no value, which the
///   field holds as a `BTreeMap<String, Option<String>>`.
/// - `text`, a name, which the field holds as an `Option<String>` and only when
///   a source sets it, because no name is the default of another.
///
/// The kind names the type of the field wherever it can, so a row cannot give a
/// field a kind and a type that disagree. A row that names a type for a kind
/// that takes none does not compile.
macro_rules! settings {
    (
        $(#[$meta:meta])*
        $name:ident($processor:literal) {
            $(
                $(#[$field_meta:meta])*
                $field:ident $(as $key:literal)?
                : $kind:ident $({ $($kind_args:tt)* })?
                $(as $ty:ty)?
                = $default:tt
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        pub struct $name {
            $(
                $(#[$field_meta])*
                pub $field: settings!(@type $kind $({ $($kind_args)* })? $(as $ty)?, $default),
            )*
        }

        impl $name {
            /// The name that a Content Config selects this processor by.
            pub const NAME: &'static str = $processor;

            /// One descriptor per field, in the order that an editor draws them.
            pub const FIELDS: &'static [FieldDescriptor] = &[
                $(
                    FieldDescriptor::new(
                        settings!(@key $field $($key)?),
                        settings!(@kind $kind $({ $($kind_args)* })?),
                        settings!(@default $kind, $default),
                    ),
                )*
            ];

            /// Applies one key of the Processor Settings.
            ///
            /// # Errors
            ///
            /// Returns [`SettingsError::UnknownField`] when the settings hold no
            /// field of `key`, [`SettingsError::WrongKind`] when `value` is of
            /// another kind than the field holds, [`SettingsError::UnknownChoice`]
            /// when a name is not one of the closed set of the field, and
            /// [`SettingsError::OutOfRange`] when the value lies outside the range
            /// of the field.
            pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
                let field = FieldDescriptor::of(Self::FIELDS, key)?;
                match field.key() {
                    $(
                        settings!(@key $field $($key)?) => self.$field = settings!(@assign $default, field, value),
                    )*
                    _ => unreachable!("the settings declare a field for every key that they take"),
                }
                Ok(())
            }

            /// Returns the canonical text of these settings.
            ///
            /// The text names the processor and then every field, in the order
            /// that the settings declare them. Two settings of two processors
            /// therefore produce different text even when they declare the same
            /// fields with the same values, and two settings of one processor
            /// differ when they differ in any field. It is therefore the
            /// identity that a request for a Member is deduplicated on: the
            /// Asset Id carries this text and not the name of the processor, so
            /// the text must name the processor for the id to tell two
            /// processors apart.
            #[must_use]
            pub fn canonical(&self) -> String {
                let mut text = String::new();
                text.push_str($processor);
                text.push(';');
                $(
                    text.push_str(settings!(@key $field $($key)?));
                    text.push('=');
                    text.push_str(&settings!(@render $default, self.$field));
                    text.push(';');
                )*
                text
            }
        }

        impl Default for $name {
            /// Creates the default settings.
            fn default() -> Self {
                Self {
                    $(
                        $field: settings!(@initial $kind, $default, settings!(@key $field $($key)?)),
                    )*
                }
            }
        }
    };
    (@type bool, required) => { Option<bool> };
    (@type bool, $default:tt) => { bool };
    (@type bool as $ty:ty, $default:tt) => {
        compile_error!("the kind bool holds a bool, so the row names no type for it")
    };
    (@type text, required) => { Option<String> };
    (@type text, $default:tt) => {
        compile_error!("the kind text holds no default, so the row names required")
    };
    (@type float { $($args:tt)* }, required) => { Option<f32> };
    (@type float { $($args:tt)* }, $default:tt) => { f32 };
    (@type float { $($args:tt)* } as $ty:ty, $default:tt) => {
        compile_error!("the kind float holds an f32, so the row names no type for it")
    };
    (@type integer { $($args:tt)* }, $default:tt) => {
        compile_error!("the kind integer holds a domain type, so the row names it with `as Type`")
    };
    (@type choice { $($args:tt)* }, $default:tt) => {
        compile_error!("the kind choice holds a domain type, so the row names it with `as Type`")
    };
    (@type integer { $($args:tt)* } as $ty:ty, required) => { Option<$ty> };
    (@type integer { $($args:tt)* } as $ty:ty, $default:tt) => { $ty };
    (@type choice { $($args:tt)* } as $ty:ty, required) => { Option<$ty> };
    (@type choice { $($args:tt)* } as $ty:ty, $default:tt) => { $ty };
    (@type table, required) => {
        Option<::std::collections::BTreeMap<String, Option<String>>>
    };
    (@type table, $default:tt) => {
        ::std::collections::BTreeMap<String, Option<String>>
    };
    (@type table as $ty:ty, $default:tt) => {
        compile_error!("the kind table holds a map of names to values, so the row names no type for it")
    };
    (@key $field:ident) => { stringify!($field) };
    (@key $field:ident $key:literal) => { $key };
    (@kind bool) => { FieldKind::Bool };
    (@kind float { min: $min:expr, max: $max:expr }) => {
        FieldKind::Float { min: $min, max: $max }
    };
    (@kind integer { min: $min:expr, max: $max:expr }) => {
        FieldKind::Integer { min: $min, max: $max }
    };
    (@kind choice { $names:expr }) => { FieldKind::Choice(&$names) };
    (@kind table) => { FieldKind::Table };
    (@kind text) => { FieldKind::Text };
    (@default bool, required) => { None };
    (@default bool, $value:tt) => { Some(FieldDefault::Bool($value)) };
    (@default float, required) => { None };
    (@default float, $value:tt) => { Some(FieldDefault::Float($value)) };
    (@default integer, required) => { None };
    (@default integer, $value:tt) => { Some(FieldDefault::Integer($value)) };
    (@default choice, required) => { None };
    (@default choice, $value:tt) => { Some(FieldDefault::Choice($value)) };
    (@default table, required) => { None };
    (@default text, required) => { None };
    (@default text, $value:tt) => {
        compile_error!("the kind text holds no default, so the row names required")
    };
    (@default table, {}) => { Some(FieldDefault::Table) };
    (@value bool, $value:tt) => { SettingValue::Bool($value) };
    (@value float, $value:tt) => { SettingValue::Float($value) };
    (@value integer, $value:tt) => { SettingValue::Integer($value) };
    (@value choice, $value:tt) => {
        SettingValue::Text(::std::string::String::from($value))
    };
    (@value table, {}) => { SettingValue::Table(::std::collections::BTreeMap::new()) };
    (@initial $kind:ident, required, $key:expr) => { None };
    (@initial $kind:ident, $default:tt, $key:expr) => {
        default_of(Self::FIELDS, $key, settings!(@value $kind, $default))
    };
    (@render required, $field:expr) => {
        match &$field {
            Some(value) => SettingField::canonical(value),
            None => String::new(),
        }
    };
    (@render $default:tt, $field:expr) => { SettingField::canonical(&$field) };
    (@assign required, $field:expr, $value:expr) => {
        Some(SettingField::from_value($field, $value)?)
    };
    (@assign $default:tt, $field:expr, $value:expr) => {
        SettingField::from_value($field, $value)?
    };
}

pub(crate) use settings;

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
    /// A name, which the field holds as an `Option<String>`.
    ///
    /// The canonical text of a name is its length and then its bytes, so a name
    /// that holds the separator of the canonical text cannot stand for two
    /// fields.
    Text,
}

/// The kind of value that one Processor Settings field holds, or that a Content
/// Config gives one field, without the range or the closed set of that field.
///
/// A field names its kind and a value names its kind, so an error that reports
/// the kind of the field beside the kind of the value names both the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// A yes or no value.
    Bool,
    /// A decimal number.
    Float,
    /// A whole number.
    Integer,
    /// A name, which a choice field matches against its closed set.
    Text,
    /// A table that maps names to a value, or to no value.
    Table,
}

impl ValueKind {
    /// Returns the text that names this kind to a reader of an error.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Bool => "a yes or no value",
            Self::Float => "a decimal number",
            Self::Integer => "a whole number",
            Self::Text => "a name",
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

    /// Returns the descriptor of `key` among `fields`.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::UnknownField`] when no field of `fields` holds
    /// `key`.
    pub(crate) fn of(fields: &'static [Self], key: &str) -> Result<&'static Self, SettingsError> {
        fields
            .iter()
            .find(|field| field.key == key)
            .ok_or_else(|| SettingsError::unknown(key))
    }

    /// Returns the yes or no value that `value` gives this field.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when `value` is not a yes or no
    /// value.
    pub(crate) fn bool(&self, value: SettingValue) -> Result<bool, SettingsError> {
        let FieldKind::Bool = self.kind else {
            panic!("the field {} holds no yes or no value", self.key);
        };
        value.into_bool(self.key)
    }

    /// Returns the decimal number that `value` gives this field, from the range
    /// that the field declares.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when `value` is not a decimal
    /// number, and [`SettingsError::OutOfRange`] when the number lies outside
    /// the range of the field.
    pub(crate) fn float(&self, value: SettingValue) -> Result<f64, SettingsError> {
        let FieldKind::Float { min, max } = self.kind else {
            panic!("the field {} holds no decimal number", self.key);
        };
        value.into_float(self.key, min, max)
    }

    /// Returns the whole number that `value` gives this field, from the range
    /// that the field declares.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when `value` is not a whole number,
    /// and [`SettingsError::OutOfRange`] when the number lies outside the range
    /// of the field.
    pub(crate) fn integer(&self, value: SettingValue) -> Result<i64, SettingsError> {
        let FieldKind::Integer { min, max } = self.kind else {
            panic!("the field {} holds no whole number", self.key);
        };
        value.into_integer(self.key, min, max)
    }

    /// Returns the value that `value` selects among `choices`, whose names are
    /// the closed set that this field lists.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when `value` is not a name, and
    /// [`SettingsError::UnknownChoice`] when the closed set of the field lists
    /// no such name.
    pub(crate) fn choice<T: Copy>(
        &self,
        value: SettingValue,
        choices: &[(&'static str, T)],
    ) -> Result<T, SettingsError> {
        let FieldKind::Choice(names) = self.kind else {
            panic!("the field {} lists no closed set", self.key);
        };
        let text = value.into_text(self.key)?;
        choices
            .iter()
            .find(|(name, _)| *name == text.as_str())
            .map(|(_, chosen)| *chosen)
            .ok_or_else(|| SettingsError::unknown_choice(self.key, names, text))
    }

    /// Returns the table that `value` gives this field.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when `value` is not a table.
    pub(crate) fn table(
        &self,
        value: SettingValue,
    ) -> Result<BTreeMap<String, Option<String>>, SettingsError> {
        let FieldKind::Table = self.kind else {
            panic!("the field {} holds no table", self.key);
        };
        value.into_table(self.key)
    }

    /// Returns the name that `value` gives this field.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when `value` is not a name.
    pub(crate) fn text(&self, value: SettingValue) -> Result<String, SettingsError> {
        let FieldKind::Text = self.kind else {
            panic!("the field {} holds no name", self.key);
        };
        value.into_text(self.key)
    }
}

/// A value that one Processor Settings field holds.
///
/// A settings declaration names the kind of each field, and the kind names the
/// type of the field wherever it can, so this trait reads a value of that type
/// out of the value that a Content Config gives the field. It is also how the
/// default of a field becomes the value that the field holds, so the default that
/// an editor shows and the default that the settings hold cannot disagree, and
/// how a value renders into the canonical text of the settings.
pub(crate) trait SettingField: Sized {
    /// Returns the value that `value` gives `field`.
    ///
    /// # Errors
    ///
    /// Returns the error of a value that the field does not hold, as the kind,
    /// the range, and the closed set of the field declare it.
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError>;

    /// Returns the text of this value.
    ///
    /// Two values that differ produce different text, so the canonical text of
    /// two settings that hold different values differs.
    fn canonical(&self) -> String;
}

impl SettingField for bool {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        field.bool(value)
    }

    fn canonical(&self) -> String {
        self.to_string()
    }
}

impl SettingField for f32 {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        Ok(field.float(value)? as f32)
    }

    fn canonical(&self) -> String {
        format!("{self:?}")
    }
}

impl SettingField for String {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        field.text(value)
    }

    fn canonical(&self) -> String {
        format!("{}:{self}", self.len())
    }
}

impl SettingField for BTreeMap<String, Option<String>> {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        field.table(value)
    }

    fn canonical(&self) -> String {
        format!("{self:?}")
    }
}

/// Returns the value that the default of the field `key` holds.
///
/// # Panics
///
/// Panics when `fields` declares no field of `key`, and when the value that the
/// declaration gives as the default is not a value of the kind of the field.
/// Both are mistakes in the declaration of the settings, never in the data.
pub(crate) fn default_of<T: SettingField>(
    fields: &'static [FieldDescriptor],
    key: &'static str,
    value: SettingValue,
) -> T {
    let field = FieldDescriptor::of(fields, key)
        .expect("the settings declare every field that holds a default");
    T::from_value(field, value)
        .unwrap_or_else(|error| panic!("the default of the field {key} is not valid: {error}"))
}

/// Returns the names of `choices`, in their order, so one table of names to
/// values holds both the closed set that a descriptor lists and the values that
/// the settings take.
#[must_use]
pub(crate) const fn names_of<T, const N: usize>(
    choices: &[(&'static str, T); N],
) -> [&'static str; N] {
    let mut names = [""; N];
    let mut index = 0;
    while index < N {
        names[index] = choices[index].0;
        index += 1;
    }
    names
}

/// Returns the name that `chosen` carries in `choices`, so the canonical text
/// of a field names the value the way a Content Config does.
///
/// # Panics
///
/// Panics when `choices` lists no such name, which is a closed set that omits one
/// of the values that the field holds.
pub(crate) fn choice_name<T: PartialEq>(choices: &[(&'static str, T)], chosen: &T) -> String {
    choices
        .iter()
        .find(|(_, choice)| choice == chosen)
        .map(|(name, _)| (*name).to_owned())
        .expect("the closed set of a field names every value that the field holds")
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
    /// Returns the kind of this value.
    #[must_use]
    pub const fn kind(&self) -> ValueKind {
        match self {
            Self::Bool(_) => ValueKind::Bool,
            Self::Float(_) => ValueKind::Float,
            Self::Integer(_) => ValueKind::Integer,
            Self::Text(_) => ValueKind::Text,
            Self::Table(_) => ValueKind::Table,
        }
    }

    /// Returns this value as a yes or no value.
    pub(crate) fn into_bool(self, key: &str) -> Result<bool, SettingsError> {
        match self {
            Self::Bool(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(key, ValueKind::Bool, &other)),
        }
    }

    /// Returns this value as a decimal number from `min` through `max`.
    pub(crate) fn into_float(self, key: &str, min: f64, max: f64) -> Result<f64, SettingsError> {
        match self {
            Self::Float(value) if (min..=max).contains(&value) => Ok(value),
            Self::Float(_) => Err(SettingsError::out_of_range(key)),
            other => Err(SettingsError::wrong_kind(key, ValueKind::Float, &other)),
        }
    }

    /// Returns this value as a whole number from `min` through `max`.
    pub(crate) fn into_integer(self, key: &str, min: i64, max: i64) -> Result<i64, SettingsError> {
        match self {
            Self::Integer(value) if (min..=max).contains(&value) => Ok(value),
            Self::Integer(_) => Err(SettingsError::out_of_range(key)),
            other => Err(SettingsError::wrong_kind(key, ValueKind::Integer, &other)),
        }
    }

    /// Returns this value as a name.
    pub(crate) fn into_text(self, key: &str) -> Result<String, SettingsError> {
        match self {
            Self::Text(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(key, ValueKind::Text, &other)),
        }
    }

    /// Returns this value as a table of names to values.
    pub(crate) fn into_table(
        self,
        key: &str,
    ) -> Result<BTreeMap<String, Option<String>>, SettingsError> {
        match self {
            Self::Table(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(key, ValueKind::Table, &other)),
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
    pub(crate) fn wrong_kind(key: &str, expected: ValueKind, found: &SettingValue) -> Self {
        Self::WrongKind {
            key: key.to_owned(),
            expected: expected.label(),
            found: found.kind().label(),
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
    /// The settings of the model processor.
    Model(ModelSettings),
    /// The settings of the model collection processor.
    ModelCollection(ModelCollectionSettings),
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
            Self::Model(_) => ModelSettings::NAME,
            Self::ModelCollection(_) => ModelCollectionSettings::NAME,
            Self::Shader(_) => ShaderSettings::NAME,
            Self::Opus(_) => OpusSettings::NAME,
            Self::Pcm(_) => PcmSettings::NAME,
        }
    }

    /// Returns the canonical text of these settings, as the settings type of the
    /// processor renders it.
    #[must_use]
    pub fn canonical(&self) -> String {
        match self {
            Self::Image(settings) => settings.canonical(),
            Self::Model(settings) => settings.canonical(),
            Self::ModelCollection(settings) => settings.canonical(),
            Self::Shader(settings) => settings.canonical(),
            Self::Opus(settings) => settings.canonical(),
            Self::Pcm(settings) => settings.canonical(),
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
            Self::Model(settings) => settings.apply(key, value),
            Self::ModelCollection(settings) => settings.apply(key, value),
            Self::Shader(settings) => settings.apply(key, value),
            Self::Opus(settings) => settings.apply(key, value),
            Self::Pcm(settings) => settings.apply(key, value),
        }
    }
}
