// SPDX-License-Identifier: GPL-3.0-or-later

//! The machinery of Processor Settings: the fields of one settings type and the
//! values that a declaration states for them.

use std::collections::BTreeMap;

use thiserror::Error;

/// Declares one Processor Settings type from one table of its fields.
///
/// A field is declared once, as `name as "key": kind { .. } as Type`, and every
/// part in `as` is optional. The declaration gives the name of the field, the
/// kind of value it holds, and the domain type it holds where the kind leaves
/// that open. Every field is required, so no declaration sets a default. The
/// macro generates the struct, the name that a declaration selects the
/// processor by, one [`FieldDescriptor`] per field, the `from_values` that
/// builds the settings from the values that a declaration states, and the
/// `canonical` that renders every field of the settings.
///
/// The key of a field is the name of the field, so a key cannot drift from the
/// field it names. A field whose key is another word names that key with `as`,
/// as in `audio_quality as "quality"`. The kind of a field states the value it
/// reads, so the kind that an editor shows and the value that the settings hold
/// cannot disagree. The kinds are:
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
/// - `text`, a name, which the field holds as a `String`.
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
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        pub struct $name {
            $(
                $(#[$field_meta])*
                pub $field: settings!(@type $kind $({ $($kind_args)* })? $(as $ty)?),
            )*
        }

        impl $name {
            /// The name that the Asset Script selects this processor by.
            pub const NAME: &'static str = $processor;

            /// One descriptor per field, in the order that an editor draws them.
            pub const FIELDS: &'static [$crate::processor::FieldDescriptor] = &[
                $(
                    $crate::processor::FieldDescriptor::new(
                        settings!(@key $field $($key)?),
                        settings!(@kind $kind $({ $($kind_args)* })?),
                    ),
                )*
            ];

            /// Builds the Processor Settings from the values that a declaration
            /// states for them.
            ///
            /// # Errors
            ///
            /// Returns [`SettingsError::UnknownField`] when `values` names a
            /// field that the settings do not hold,
            /// [`SettingsError::MissingField`] when a field of the settings has
            /// no value in `values`, [`SettingsError::WrongKind`] when a value
            /// is of another kind than the field holds,
            /// [`SettingsError::UnknownChoice`] when a name is not one of the
            /// closed set of the field, and [`SettingsError::OutOfRange`] when
            /// the value lies outside the range of the field.
            pub fn from_values(
                mut values: ::std::collections::BTreeMap<String, $crate::processor::SettingValue>,
            ) -> Result<Self, $crate::processor::SettingsError> {
                for key in values.keys() {
                    if !Self::FIELDS.iter().any(|field| field.key() == key) {
                        return Err($crate::processor::SettingsError::unknown($processor, key));
                    }
                }
                Ok(Self {
                    $(
                        $field: settings!(
                            @value $kind $({ $($kind_args)* })? $(as $ty)? ;
                            $processor, settings!(@key $field $($key)?), values
                        )?,
                    )*
                })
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
                    text.push_str(&settings!(
                        @render $kind $({ $($kind_args)* })? $(as $ty)? ; self.$field
                    ));
                    text.push(';');
                )*
                text
            }
        }

    };
    (@type bool) => { bool };
    (@type bool as $ty:ty) => {
        compile_error!("the kind bool holds a bool, so the row names no type for it")
    };
    (@type text) => { String };
    (@type text as $ty:ty) => {
        compile_error!("the kind text holds a name, so the row names no type for it")
    };
    (@type float { $($args:tt)* }) => { f32 };
    (@type float { $($args:tt)* } as $ty:ty) => {
        compile_error!("the kind float holds an f32, so the row names no type for it")
    };
    (@type integer { $($args:tt)* }) => {
        compile_error!("the kind integer holds a domain type, so the row names it with `as Type`")
    };
    (@type choice { $($args:tt)* }) => {
        compile_error!("the kind choice holds a domain type, so the row names it with `as Type`")
    };
    (@type integer { $($args:tt)* } as $ty:ty) => { $ty };
    (@type choice { $($args:tt)* } as $ty:ty) => { $ty };
    (@type table) => {
        ::std::collections::BTreeMap<String, Option<String>>
    };
    (@type table as $ty:ty) => {
        compile_error!("the kind table holds a map of names to values, so the row names no type for it")
    };
    (@key $field:ident) => { stringify!($field) };
    (@key $field:ident $key:literal) => { $key };
    (@kind bool) => { $crate::processor::FieldKind::Bool };
    (@kind float { min: $min:expr, max: $max:expr }) => {
        $crate::processor::FieldKind::Float { min: $min, max: $max }
    };
    (@kind integer { min: $min:expr, max: $max:expr }) => {
        $crate::processor::FieldKind::Integer { min: $min, max: $max }
    };
    (@kind choice { $names:expr }) => { $crate::processor::FieldKind::Choice(&$names) };
    (@kind table) => { $crate::processor::FieldKind::Table };
    (@kind text) => { $crate::processor::FieldKind::Text };
    (@render bool ; $field:expr) => { $field.to_string() };
    (@render text ; $field:expr) => { format!("{}:{}", $field.len(), $field) };
    (@render float { $($args:tt)* } ; $field:expr) => { format!("{:?}", $field) };
    (@render table ; $field:expr) => { format!("{:?}", $field) };
    (@render integer { $($args:tt)* } as $ty:ty ; $field:expr) => {
        <$ty as crate::processor::settings::IntegerField>::canonical(&$field)
    };
    (@render choice { $($args:tt)* } as $ty:ty ; $field:expr) => {
        <$ty as crate::processor::settings::ChoiceField>::canonical(&$field)
    };
    (@value bool ; $processor:expr, $key:expr, $values:expr) => {
        $values.remove($key)
            .ok_or_else(|| $crate::processor::SettingsError::missing($processor, $key))?
            .into_bool($processor, $key)
    };
    (@value text ; $processor:expr, $key:expr, $values:expr) => {
        $values.remove($key)
            .ok_or_else(|| $crate::processor::SettingsError::missing($processor, $key))?
            .into_text($processor, $key)
    };
    (@value table ; $processor:expr, $key:expr, $values:expr) => {
        $values.remove($key)
            .ok_or_else(|| $crate::processor::SettingsError::missing($processor, $key))?
            .into_table($processor, $key)
    };
    (@value float { min: $min:expr, max: $max:expr } ; $processor:expr, $key:expr, $values:expr) => {
        $values.remove($key)
            .ok_or_else(|| $crate::processor::SettingsError::missing($processor, $key))?
            .into_float($processor, $key, $min, $max)
            .map(|value| value as f32)
    };
    (@value integer { min: $min:expr, max: $max:expr } as $ty:ty ; $processor:expr, $key:expr, $values:expr) => {
        crate::processor::settings::integer_of::<$ty>(
            $processor,
            $key,
            $min,
            $max,
            $values.remove($key)
                .ok_or_else(|| $crate::processor::SettingsError::missing($processor, $key))?,
        )
    };
    (@value choice { $names:expr } as $ty:ty ; $processor:expr, $key:expr, $values:expr) => {
        crate::processor::settings::choice_of::<$ty>(
            $processor,
            $key,
            &$names,
            $values.remove($key)
                .ok_or_else(|| $crate::processor::SettingsError::missing($processor, $key))?,
        )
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
    /// A name, which the field holds as a `String`.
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

/// One field of one Processor Settings type, as an editor reads it.
///
/// Every field is required, so the descriptor holds no default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldDescriptor {
    key: &'static str,
    kind: FieldKind,
}

impl FieldDescriptor {
    /// Creates the descriptor of one field.
    ///
    /// # Panics
    ///
    /// Panics when `key` is `source` or `cook`, the two keys of a Root
    /// Declaration that are reserved for the source and the processor. The
    /// Processor Registry refuses a Processor Settings field with either name.
    #[must_use]
    pub const fn new(key: &'static str, kind: FieldKind) -> Self {
        assert!(
            !is_reserved(key),
            "a Processor Settings field may not carry the reserved Root Declaration key source or cook"
        );
        Self { key, kind }
    }

    /// Returns the key that a declaration names this field by.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// Returns the kind of value this field holds.
    #[must_use]
    pub const fn kind(&self) -> FieldKind {
        self.kind
    }
}

/// Returns whether `key` is `source` or `cook`, the two reserved keys of a Root
/// Declaration.
const fn is_reserved(key: &str) -> bool {
    let bytes = key.as_bytes();
    (bytes.len() == 6
        && bytes[0] == b's'
        && bytes[1] == b'o'
        && bytes[2] == b'u'
        && bytes[3] == b'r'
        && bytes[4] == b'c'
        && bytes[5] == b'e')
        || (bytes.len() == 4
            && bytes[0] == b'c'
            && bytes[1] == b'o'
            && bytes[2] == b'o'
            && bytes[3] == b'k')
}

/// Returns the whole number of the field `key` of `processor` that `value`
/// gives, whose type is a domain type that holds only the numbers the field
/// accepts, and which range `min` through `max`.
///
/// # Errors
///
/// Returns [`SettingsError::WrongKind`] when `value` is not a whole number,
/// and [`SettingsError::OutOfRange`] when the number is outside the range or
/// the domain type holds no such number.
pub(crate) fn integer_of<T: IntegerField>(
    processor: &'static str,
    key: &str,
    min: i64,
    max: i64,
    value: SettingValue,
) -> Result<T, SettingsError> {
    let number = value.into_integer(processor, key, min, max)?;
    T::of_integer(processor, key, number)
}

/// Returns the value of the closed set of the field `key` of `processor` that
/// `value` names, whose names are `names`.
///
/// # Errors
///
/// Returns [`SettingsError::WrongKind`] when `value` is not a name, and
/// [`SettingsError::UnknownChoice`] when the closed set lists no such name.
pub(crate) fn choice_of<T: ChoiceField>(
    processor: &'static str,
    key: &str,
    names: &'static [&'static str],
    value: SettingValue,
) -> Result<T, SettingsError> {
    let text = value.into_text(processor, key)?;
    T::of_name(&text).ok_or_else(|| SettingsError::unknown_choice(processor, key, names, text))
}

/// A whole number field of one Processor Settings type, whose value is a domain
/// type that holds only the numbers the field accepts.
pub(crate) trait IntegerField: Sized {
    /// Returns the value of `number`, or the error of a number that this type
    /// cannot hold.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::OutOfRange`] when this type holds no value of
    /// `number`.
    fn of_integer(processor: &'static str, key: &str, number: i64) -> Result<Self, SettingsError>;

    /// Returns the text of this value, which two values that differ never share.
    fn canonical(&self) -> String;
}

/// A closed set field of one Processor Settings type, whose value is a domain
/// type that holds only the names the field lists.
pub(crate) trait ChoiceField: Copy + Sized {
    /// Returns the value that `name` names in the closed set of this type, or
    /// `None` when the closed set lists no such name.
    fn of_name(name: &str) -> Option<Self>;

    /// Returns the text of this value, which two values that differ never share.
    fn canonical(&self) -> String;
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
/// of a field names the value the way a Root Declaration does.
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

/// One value that a Root Declaration gives to one Processor Settings field.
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

    /// Returns this value as a yes or no value of a field of `processor`.
    pub(crate) fn into_bool(
        self,
        processor: &'static str,
        key: &str,
    ) -> Result<bool, SettingsError> {
        match self {
            Self::Bool(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(
                processor,
                key,
                ValueKind::Bool,
                &other,
            )),
        }
    }

    /// Returns this value as a decimal number of a field of `processor`, from
    /// `min` through `max`.
    pub(crate) fn into_float(
        self,
        processor: &'static str,
        key: &str,
        min: f64,
        max: f64,
    ) -> Result<f64, SettingsError> {
        match self {
            Self::Float(value) if (min..=max).contains(&value) => Ok(value),
            Self::Float(_) => Err(SettingsError::out_of_range(processor, key)),
            other => Err(SettingsError::wrong_kind(
                processor,
                key,
                ValueKind::Float,
                &other,
            )),
        }
    }

    /// Returns this value as a whole number of a field of `processor`, from
    /// `min` through `max`.
    pub(crate) fn into_integer(
        self,
        processor: &'static str,
        key: &str,
        min: i64,
        max: i64,
    ) -> Result<i64, SettingsError> {
        match self {
            Self::Integer(value) if (min..=max).contains(&value) => Ok(value),
            Self::Integer(_) => Err(SettingsError::out_of_range(processor, key)),
            other => Err(SettingsError::wrong_kind(
                processor,
                key,
                ValueKind::Integer,
                &other,
            )),
        }
    }

    /// Returns this value as a name of a field of `processor`.
    pub(crate) fn into_text(
        self,
        processor: &'static str,
        key: &str,
    ) -> Result<String, SettingsError> {
        match self {
            Self::Text(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(
                processor,
                key,
                ValueKind::Text,
                &other,
            )),
        }
    }

    /// Returns this value as a table of names to values of a field of `processor`.
    pub(crate) fn into_table(
        self,
        processor: &'static str,
        key: &str,
    ) -> Result<BTreeMap<String, Option<String>>, SettingsError> {
        match self {
            Self::Table(value) => Ok(value),
            other => Err(SettingsError::wrong_kind(
                processor,
                key,
                ValueKind::Table,
                &other,
            )),
        }
    }
}

/// A reason one Processor Settings field did not take a value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SettingsError {
    /// The Processor Settings hold no field of that key.
    #[error("the {processor} Processor Settings hold no field named {key}")]
    UnknownField {
        /// The processor whose settings hold no such field.
        processor: &'static str,
        /// The key that the settings hold no field of.
        key: String,
    },
    /// The value is of another kind than the field holds.
    #[error("the field {key} of the {processor} Processor Settings holds {expected}, not {found}")]
    WrongKind {
        /// The processor whose settings hold the field.
        processor: &'static str,
        /// The key of the field.
        key: String,
        /// The kind of value that the field holds.
        expected: &'static str,
        /// The kind of value that the settings were given.
        found: &'static str,
    },
    /// The value is not one of the names of the closed set of the field.
    #[error(
        "the field {key} of the {processor} Processor Settings holds one of {}, not {value}",
        .choices.join(", ")
    )]
    UnknownChoice {
        /// The processor whose settings hold the field.
        processor: &'static str,
        /// The key of the field.
        key: String,
        /// The names of the closed set that the field holds.
        choices: &'static [&'static str],
        /// The name that the settings were given.
        value: String,
    },
    /// The value lies outside the range of the field.
    #[error(
        "the field {key} of the {processor} Processor Settings holds a value outside its range"
    )]
    OutOfRange {
        /// The processor whose settings hold the field.
        processor: &'static str,
        /// The key of the field.
        key: String,
    },
    /// A field holds no value, so nothing can build the settings.
    #[error("the field {key} of the {processor} Processor Settings is required and holds no value")]
    MissingField {
        /// The processor whose settings hold the field.
        processor: &'static str,
        /// The key of the field.
        key: String,
    },
}

impl SettingsError {
    /// Returns the error of a key that the settings of `processor` hold no field
    /// of.
    pub(crate) fn unknown(processor: &'static str, key: &str) -> Self {
        Self::UnknownField {
            processor,
            key: key.to_owned(),
        }
    }

    /// Returns the error of a value of another kind than the field of
    /// `processor` holds.
    pub(crate) fn wrong_kind(
        processor: &'static str,
        key: &str,
        expected: ValueKind,
        found: &SettingValue,
    ) -> Self {
        Self::WrongKind {
            processor,
            key: key.to_owned(),
            expected: expected.label(),
            found: found.kind().label(),
        }
    }

    /// Returns the error of a name outside the closed set of the field of
    /// `processor`.
    pub(crate) fn unknown_choice(
        processor: &'static str,
        key: &str,
        choices: &'static [&'static str],
        value: String,
    ) -> Self {
        Self::UnknownChoice {
            processor,
            key: key.to_owned(),
            choices,
            value,
        }
    }

    /// Returns the error of a field of `processor` that holds no value.
    pub(crate) fn missing(processor: &'static str, key: &str) -> Self {
        Self::MissingField {
            processor,
            key: key.to_owned(),
        }
    }

    /// Returns the error of a value outside the range of the field of
    /// `processor`.
    pub(crate) fn out_of_range(processor: &'static str, key: &str) -> Self {
        Self::OutOfRange {
            processor,
            key: key.to_owned(),
        }
    }
}
