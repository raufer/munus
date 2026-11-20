// SPDX-License-Identifier: Apache-2.0
//! A typed field of a declared kind, and the closed list of the types a field may have.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Name, Natural, Open, expect};

/// The type of a typed field of a declared kind (§6.6): one of a closed list, which an adopter never extends.
///
/// Every field's value travels as a string, which its type spells. A field
/// of `number` holds a whole number of 64 bits; whether a number may hold a
/// fraction is not decided, and none does.
///
/// # Examples
///
/// ```
/// use munus_wire::FieldType;
///
/// assert!(FieldType::Number.admits("-25000"));
/// assert!(!FieldType::Number.admits("19.99"));
/// assert!(FieldType::Timestamp.admits("1209600"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FieldType {
    /// A value of a list of values, by its preferred name.
    Value,
    /// A whole number from −9223372036854775808 to 9223372036854775807, in decimal digits with no leading zero, and `-` before one below zero.
    Number,
    /// An instant, in whole seconds, as the ledger's time is written: a [`Natural`].
    Timestamp,
    /// A free text, which is a value and never a name.
    Text,
}

impl FieldType {
    /// Every type, in the order of the list.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::FieldType::ALL.len(), 4);
    /// ```
    pub const ALL: &'static [Self] = &[Self::Value, Self::Number, Self::Timestamp, Self::Text];

    /// Returns whether `value` is spelt as a value of a field of this type.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::FieldType;
    ///
    /// assert!(FieldType::Value.admits("steel"));
    /// assert!(!FieldType::Text.admits(""));
    /// assert!(!FieldType::Number.admits("-0"));
    /// ```
    #[must_use]
    pub fn admits(self, value: &str) -> bool {
        match self {
            Self::Value | Self::Text => !value.is_empty(),
            Self::Number => {
                let digits = value.strip_prefix('-').unwrap_or(value);
                let spelt = !digits.is_empty()
                    && digits.bytes().all(|byte| byte.is_ascii_digit())
                    && !(digits.len() > 1 && digits.starts_with('0'))
                    && value != "-0";
                spelt && value.parse::<i64>().is_ok()
            }
            Self::Timestamp => Natural::new(value).is_ok(),
        }
    }
}

/// How a field is tied to its list of values.
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::Strength::Extensible)?, r#""extensible""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Strength {
    /// A listed value only.
    Required,
    /// A listed value where one applies, otherwise one added to the list.
    Extensible,
    /// Any value.
    Open,
}

impl Strength {
    /// Every strength, from the strictest.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Strength::ALL.first(), Some(&munus_wire::Strength::Required));
    /// ```
    pub const ALL: &'static [Self] = &[Self::Required, Self::Extensible, Self::Open];
}

/// A typed field of a declared kind of message, report or record, as its declaration states it (§6.6).
///
/// # Examples
///
/// ```
/// use munus_wire::{Field, FieldType, Name, Open};
///
/// let mut field = Field::new(FieldType::Number);
/// field.unit = Some(Name::new("usd")?);
/// let line = serde_json::to_string(&field)?;
/// assert_eq!(line, r#"{"type":"number","unit":"usd"}"#);
/// assert_eq!(serde_json::from_str::<Field>(&line)?.field_type, Open::Known(FieldType::Number));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Field {
    /// The field's type.
    #[serde(rename = "type")]
    pub field_type: Open<FieldType>,
    /// The unit its number is in, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Name")]
    pub unit: Option<Name>,
    /// The list of values it is tied to, where it is a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Name")]
    pub list: Option<Name>,
    /// How it is tied to that list, where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Strength>")]
    pub strength: Option<Open<Strength>>,
}

/// How a field's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Field")]
struct FieldFields {
    /// The field's type.
    #[serde(rename = "type")]
    field_type: Open<FieldType>,
    /// The unit, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    unit: Option<Name>,
    /// The list of values, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    list: Option<Name>,
    /// The strength, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    strength: Option<Open<Strength>>,
}

expect::own_object!(Field, fields FieldFields, "a field, which is a JSON object");

impl Field {
    /// Returns the field of type `field_type`, with no unit, no list and no strength.
    ///
    /// # Examples
    ///
    /// ```
    /// let field = munus_wire::Field::new(munus_wire::FieldType::Text);
    /// assert!(field.unit.is_none() && field.list.is_none() && field.strength.is_none());
    /// ```
    #[must_use]
    pub const fn new(field_type: FieldType) -> Self {
        Self {
            field_type: Open::Known(field_type),
            unit: None,
            list: None,
            strength: None,
        }
    }
}

impl<'de> Deserialize<'de> for Open<FieldType> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

impl<'de> Deserialize<'de> for Open<Strength> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}
