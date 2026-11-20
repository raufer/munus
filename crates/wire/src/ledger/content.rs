// SPDX-License-Identifier: Apache-2.0
//! A fact's content, which the plane never interprets, and the rule on the whole numbers a free value may hold.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Error;
use crate::ledger::digest::{self, Digest};

/// The largest whole number that a free value holds as a JSON number: 2^53 − 1, the last that a double holds with every whole number below it.
const LARGEST: u64 = (1 << 53) - 1;

/// The content of a fact: any JSON value, which the plane never interprets (§1.2).
///
/// It travels apart from the envelope, so that `redact` can remove it and
/// leave the entry (§7), and the act's digest covers it through the
/// content's own digest. A whole number in it lies within ±9007199254740991:
/// a number of 64 bits travels as a string, and the reader refuses one past
/// that as a JSON number.
///
/// # Examples
///
/// ```
/// use munus_wire::Content;
/// use serde_json::json;
///
/// let content = Content::new(json!({ "b": 2, "a": [1.50, "€"] }));
/// assert_eq!(content.hashed()?, r#"{"content":{"a":[1.5,"€"],"b":2}}"#);
/// assert_eq!(content.digest()?, Content::new(json!({ "a": [1.5, "€"], "b": 2 })).digest()?);
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content(Value);

/// What a content's digest is taken of: the content under the one key `content`.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The content.
    content: &'a Value,
}

impl Content {
    /// Returns the content that holds `value`.
    ///
    /// # Examples
    ///
    /// ```
    /// let content = munus_wire::Content::new(serde_json::json!("A quote, please."));
    /// assert_eq!(content.value(), "A quote, please.");
    /// ```
    #[must_use]
    pub const fn new(value: Value) -> Self {
        Self(value)
    }

    /// Returns the value the content holds.
    ///
    /// # Examples
    ///
    /// ```
    /// let content = munus_wire::Content::new(serde_json::json!([1]));
    /// assert_eq!(content.value(), &serde_json::json!([1]));
    /// ```
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.0
    }

    /// Returns the content's hashed form: `{"content":` and the value, in the form of RFC 8785, then `}`.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when the value holds a whole number past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// let content = munus_wire::Content::new(serde_json::json!(1e21));
    /// assert_eq!(content.hashed()?, r#"{"content":1e+21}"#);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn hashed(&self) -> Result<String, Error> {
        digest::hashed(&Wrapped { content: &self.0 })
    }

    /// Returns the content's digest, which the guard on repeats compares (§6.7).
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when the value holds a whole number past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Content, Error};
    ///
    /// assert!(Content::new(serde_json::json!(9_007_199_254_740_991_u64)).digest().is_ok());
    /// assert_eq!(Content::new(serde_json::json!(9_007_199_254_740_992_u64)).digest(), Err(Error::NotHashable));
    /// ```
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }
}

/// Says why `value` cannot travel as a free value of the kernel's words: it
/// holds a whole number past ±9007199254740991 as a JSON number.
pub(crate) fn check_numbers(value: &Value) -> Result<(), String> {
    match value {
        Value::Number(number) => {
            let past = number.as_u64().is_some_and(|whole| whole > LARGEST)
                || number
                    .as_i64()
                    .is_some_and(|whole| whole.unsigned_abs() > LARGEST);
            if past {
                Err(format!(
                    "the number `{number}` is a whole number past ±9007199254740991, which travels as a string"
                ))
            } else {
                Ok(())
            }
        }
        Value::Array(items) => items.iter().try_for_each(check_numbers),
        Value::Object(fields) => fields.values().try_for_each(check_numbers),
        Value::Null | Value::Bool(_) | Value::String(_) => Ok(()),
    }
}

impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        check_numbers(&value).map_err(D::Error::custom)?;
        Ok(Self(value))
    }
}

impl JsonSchema for Content {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Content")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "description": "A fact's content: any JSON value, which the plane never interprets." })
    }
}
