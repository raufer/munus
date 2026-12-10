// SPDX-License-Identifier: Apache-2.0
//! What the reader expected, and what came instead, in a reader's words: the kinds of JSON and the crate's own names, and no type of Rust.
//!
//! Every reader of the crate reads the kinds of value it takes, and refuses
//! any other as `expected <what it takes>, not <what came>`. Each of the
//! crate's objects is read from a JSON object alone, never from a list by
//! position. What the JSON library says of text that is not JSON stays its own.

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;
use std::num::NonZeroU32;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// A kind of JSON value that a reader takes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `true` or `false`.
    Truth,
    /// A number.
    Number,
    /// A string.
    Text,
    /// An array.
    List,
    /// An object.
    Object,
}

/// A reader that takes values of `kinds` alone, and refuses any other in a reader's words.
pub(crate) struct Plain<V> {
    /// The reader of the kinds it takes.
    visitor: V,
    /// The kinds it takes.
    kinds: &'static [Kind],
}

impl<V> Plain<V> {
    /// Returns the reader that hands values of `kinds` to `visitor`.
    pub(crate) const fn new(visitor: V, kinds: &'static [Kind]) -> Self {
        Self { visitor, kinds }
    }
}

impl<'de, V: Visitor<'de>> Plain<V> {
    /// Returns the reader within when it takes `kind`, or the refusal of what came.
    fn taking<E: Error>(self, kind: Kind, came: impl FnOnce() -> String) -> Result<V, E> {
        if self.kinds.contains(&kind) {
            Ok(self.visitor)
        } else {
            Err(self.refusal(&came()))
        }
    }

    /// Returns the refusal of `came`.
    fn refusal<E: Error>(&self, came: &str) -> E {
        refuse(
            &Shown(|formatter: &mut fmt::Formatter<'_>| self.visitor.expecting(formatter)),
            &came,
        )
    }
}

/// Returns the refusal of `came` where `expected` was expected.
pub(crate) fn refuse<E: Error>(expected: &dyn fmt::Display, came: &dyn fmt::Display) -> E {
    E::custom(format_args!("expected {expected}, not {came}"))
}

/// Returns a string as a reader of JSON would see it written.
pub(crate) fn quoted(text: &str) -> String {
    format!(
        "the text {}",
        serde_json::to_string(text).unwrap_or_default()
    )
}

/// A text that a function writes.
struct Shown<F>(F);

impl<F: Fn(&mut fmt::Formatter<'_>) -> fmt::Result> fmt::Display for Shown<F> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.0)(formatter)
    }
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Plain<V> {
    type Value = V::Value;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        self.visitor.expecting(formatter)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<V::Value, E> {
        self.taking(Kind::Truth, || format!("`{value}`"))?
            .visit_bool(value)
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<V::Value, E> {
        self.taking(Kind::Number, || format!("the number `{value}`"))?
            .visit_i64(value)
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<V::Value, E> {
        self.taking(Kind::Number, || format!("the number `{value}`"))?
            .visit_u64(value)
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<V::Value, E> {
        self.taking(Kind::Number, || format!("the number `{value:?}`"))?
            .visit_f64(value)
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<V::Value, E> {
        self.taking(Kind::Text, || quoted(value))?.visit_str(value)
    }

    fn visit_borrowed_str<E: Error>(self, value: &'de str) -> Result<V::Value, E> {
        self.taking(Kind::Text, || quoted(value))?
            .visit_borrowed_str(value)
    }

    fn visit_string<E: Error>(self, value: String) -> Result<V::Value, E> {
        self.taking(Kind::Text, || quoted(&value))?
            .visit_string(value)
    }

    fn visit_unit<E: Error>(self) -> Result<V::Value, E> {
        Err(self.refusal("`null`"))
    }

    fn visit_none<E: Error>(self) -> Result<V::Value, E> {
        Err(self.refusal("`null`"))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, access: A) -> Result<V::Value, A::Error> {
        self.taking(Kind::List, || "a list".to_owned())?
            .visit_seq(access)
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<V::Value, A::Error> {
        self.taking(Kind::Object, || "an object".to_owned())?
            .visit_map(access)
    }
}

/// Reads a string, which `what` names, such as `a path`.
pub(crate) fn string<'de, D: Deserializer<'de>>(
    deserializer: D,
    what: &'static str,
) -> Result<String, D::Error> {
    deserializer.deserialize_any(Plain::new(Spelling(what), &[Kind::Text]))
}

/// Reads a string, which it names.
struct Spelling(&'static str);

impl Visitor<'_> for Spelling {
    type Value = String;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(self.0)
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<String, E> {
        Ok(text.to_owned())
    }

    fn visit_string<E: Error>(self, text: String) -> Result<String, E> {
        Ok(text)
    }
}

/// Reads `true` or `false`.
pub(crate) fn truth<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    deserializer.deserialize_any(Plain::new(Truth, &[Kind::Truth]))
}

/// Reads `true` or `false`.
struct Truth;

impl Visitor<'_> for Truth {
    type Value = bool;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("`true` or `false`")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<bool, E> {
        Ok(value)
    }
}

/// Reads a whole number from `low` to `high`, written with no fraction and no exponent.
fn whole<'de, D: Deserializer<'de>>(deserializer: D, low: u32, high: u32) -> Result<u32, D::Error> {
    deserializer.deserialize_any(Plain::new(Whole { low, high }, &[Kind::Number]))
}

/// Reads a whole number from `low` to `high`.
struct Whole {
    /// The least it reads.
    low: u32,
    /// The most it reads.
    high: u32,
}

impl Whole {
    /// Returns the refusal of the number `came`.
    fn refusal<E: Error>(&self, came: &dyn fmt::Display) -> E {
        refuse(
            &Shown(|formatter: &mut fmt::Formatter<'_>| self.expecting(formatter)),
            &format_args!("the number `{came}`"),
        )
    }
}

impl Visitor<'_> for Whole {
    type Value = u32;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(
            formatter,
            "a whole number from {} to {}",
            self.low, self.high
        )
    }

    fn visit_u64<E: Error>(self, number: u64) -> Result<u32, E> {
        u32::try_from(number)
            .ok()
            .filter(|number| (self.low..=self.high).contains(number))
            .ok_or_else(|| self.refusal(&number))
    }

    fn visit_i64<E: Error>(self, number: i64) -> Result<u32, E> {
        match u64::try_from(number) {
            Ok(number) => self.visit_u64(number),
            Err(_) => Err(self.refusal(&number)),
        }
    }

    fn visit_f64<E: Error>(self, number: f64) -> Result<u32, E> {
        Err(self.refusal(&format_args!("{number:?}")))
    }
}

/// Reads a leaf's timeout: a whole number of seconds, from 1 to 4294967295.
pub(crate) fn seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<NonZeroU32, D::Error> {
    let seconds = whole(deserializer, 1, u32::MAX)?;
    NonZeroU32::new(seconds).ok_or_else(|| D::Error::custom("a timeout is at least 1 second"))
}

/// Reads the number of an exit class that a code sets: a whole number from 1 to 7.
pub(crate) fn exit_class<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
    let number = whole(deserializer, 1, 7)?;
    u8::try_from(number).map_err(|_| D::Error::custom("an exit class is a number from 1 to 7"))
}

/// Reads the status of an HTTP answer that refuses: a whole number from 400 to 599.
pub(crate) fn status<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
    let number = whole(deserializer, 400, 599)?;
    u16::try_from(number).map_err(|_| D::Error::custom("a status is a number from 400 to 599"))
}

/// Reads a list, each of its items as the item's own reader reads it.
pub(crate) fn list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    deserializer.deserialize_any(Plain::new(Items(PhantomData), &[Kind::List]))
}

/// Reads the items of a list.
struct Items<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for Items<T> {
    type Value = Vec<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a list")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Vec<T>, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = access.next_element()? {
            items.push(item);
        }
        Ok(items)
    }
}

/// Reads a free object: its keys and values as they came, and of a key given twice, the last value.
pub(crate) fn object<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Map<String, Value>, D::Error> {
    deserializer.deserialize_any(Plain::new(Entries, &[Kind::Object]))
}

/// Reads a free object, as a field that may borrow when it is written.
pub(crate) fn object_cow<'de, 'a, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Cow<'a, Map<String, Value>>, D::Error> {
    object(deserializer).map(Cow::Owned)
}

/// Reads a free object of a field that, when it is present, holds one and is never `null`.
pub(crate) fn present_object<'de, 'a, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Cow<'a, Map<String, Value>>>, D::Error> {
    object(deserializer).map(|object| Some(Cow::Owned(object)))
}

/// Reads a field that, when it is present, holds a `T` and is never `null`.
pub(crate) fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// Reads the entries of a free object.
struct Entries;

impl<'de> Visitor<'de> for Entries {
    type Value = Map<String, Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Map<String, Value>, A::Error> {
        let mut object = Map::new();
        while let Some((key, value)) = access.next_entry::<String, Value>()? {
            object.insert(key, value);
        }
        Ok(object)
    }
}

/// One of the crate's objects, read from a JSON object alone.
pub(crate) trait Fields<'de>: Sized {
    /// What the object is, as the reader names it, such as `a leaf, which is a JSON object`.
    const WHAT: &'static str;

    /// Reads the object's fields.
    fn fields<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error>;
}

/// Reads one of the crate's objects from a JSON object alone.
pub(crate) fn fields<'de, D: Deserializer<'de>, T: Fields<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    deserializer.deserialize_any(Plain::new(Struct(PhantomData::<T>), &[Kind::Object]))
}

/// Reads the fields of one of the crate's objects.
struct Struct<T>(PhantomData<T>);

impl<'de, T: Fields<'de>> Visitor<'de> for Struct<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(T::WHAT)
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<T, A::Error> {
        T::fields(MapAccessDeserializer::new(access))
    }
}

/// Reads one of the crate's objects from a JSON object alone.
///
/// With `fields`, a private mirror whose `#[serde(remote = "…")]` derives the
/// reading of the type's fields, which the compiler holds to the type's own;
/// with `checked`, the line that the type is read as, then checked by
/// `TryFrom`.
macro_rules! own_object {
    ($name:ty, fields $fields:ty, $what:literal) => {
        impl<'de> crate::expect::Fields<'de> for $name {
            const WHAT: &'static str = $what;

            fn fields<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <$fields>::deserialize(deserializer)
            }
        }

        crate::expect::own_object!(@read $name);
    };
    ($name:ty, checked $line:ty, $what:literal) => {
        impl<'de> crate::expect::Fields<'de> for $name {
            const WHAT: &'static str = $what;

            fn fields<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let line = <$line as serde::Deserialize>::deserialize(deserializer)?;
                Self::try_from(line).map_err(<D::Error as serde::de::Error>::custom)
            }
        }

        crate::expect::own_object!(@read $name);
    };
    (@read $name:ty) => {
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                crate::expect::fields(deserializer)
            }
        }
    };
}

pub(crate) use own_object;

#[cfg(test)]
mod tests {
    use serde::de::DeserializeOwned;

    use crate::{Code, Description, Leaf, NextAction, Path, Word};

    /// Returns what the reader says of `line` read as a `T`, without its place in the line.
    fn said<T: DeserializeOwned>(line: &str) -> String {
        let error = serde_json::from_str::<T>(line).err().unwrap().to_string();
        error
            .rsplit_once(" at line ")
            .map_or(error.clone(), |(said, _)| said.to_owned())
    }

    /// Each of the crate's objects is read from a JSON object alone, never from a list
    /// by position.
    ///
    /// Scenario: a word, a next action and a description's tree, each given as a list
    /// that holds its fields in their order, and a leaf given as the number `5`.
    ///
    /// Expected behavior:
    /// - the word is refused: `expected a word, which is a JSON object, not a list`;
    /// - the next action is refused: `expected a next action, which is a JSON
    ///   object, not a list`;
    /// - the tree is refused: `expected a tree, which is a JSON object, not a list`;
    /// - the leaf is refused: `` expected a leaf, which is a JSON object, not the
    ///   number `5` ``.
    #[test]
    fn each_of_the_crate_s_objects_is_read_from_an_object_alone_never_from_a_list() {
        assert_eq!(
            said::<Word>(r#"["seat","A place.","§3.5"]"#),
            "expected a word, which is a JSON object, not a list"
        );
        assert_eq!(
            said::<NextAction>(r#"["munus describe","Describes."]"#),
            "expected a next action, which is a JSON object, not a list"
        );
        assert_eq!(
            said::<Description>(r#"{"tree":[[["describe","Describes."]]]}"#),
            "expected a tree, which is a JSON object, not a list"
        );
        assert_eq!(
            said::<Leaf>("5"),
            "expected a leaf, which is a JSON object, not the number `5`"
        );
    }

    /// The reader names what came in a reader's words.
    ///
    /// Scenario: a path given as `true`, as an object, as `null` and as the number
    /// `1.5`; a code given as the text `"conflict"`, which is no code; and a leaf
    /// whose `result` is a list.
    ///
    /// Expected behavior:
    /// - the path is refused, in turn, as `` expected a path, not `true` ``,
    ///   `expected a path, not an object`, `` expected a path, not `null` `` and
    ///   `` expected a path, not the number `1.5` ``;
    /// - the code is refused as ``expected a code, one of `generic`, `usage`,
    ///   `not_found`, `refused`, `unauthenticated`, `invalid_input`, `transient`,
    ///   not the text "conflict"``;
    /// - the leaf is refused as `expected an object, not a list`.
    #[test]
    fn the_reader_names_what_came_in_a_reader_s_words() {
        assert_eq!(said::<Path>("true"), "expected a path, not `true`");
        assert_eq!(said::<Path>("{}"), "expected a path, not an object");
        assert_eq!(said::<Path>("null"), "expected a path, not `null`");
        assert_eq!(said::<Path>("1.5"), "expected a path, not the number `1.5`");
        assert_eq!(
            said::<Code>(r#""conflict""#),
            "expected a code, one of `generic`, `usage`, `not_found`, `refused`, `unauthenticated`, `invalid_input`, `transient`, not the text \"conflict\""
        );
        let leaf = |timeout: &str| {
            format!(
                r#"{{"path":"describe","description":"d","template":"t","parameters":{{}},"result":[],"examples":[],"effect":"read","errors":[],"timeout_seconds":{timeout}}}"#
            )
        };
        assert_eq!(said::<Leaf>(&leaf("1")), "expected an object, not a list");
    }

    /// A whole number is read only in its range, and only when it is written with no
    /// fraction.
    ///
    /// Scenario: a leaf whose `timeout_seconds`, a whole number from 1 to 4294967295,
    /// is given as `0`, `-1`, `4294967296`, `5.0`, `1e1` and the text `"5"`; and a
    /// code's description whose `exit_class`, a whole number from 1 to 7, is `8`.
    ///
    /// Expected behavior:
    /// - each timeout is refused as `expected a whole number from 1 to 4294967295,
    ///   not` what came: the number `0`, `-1`, `4294967296` or `5.0`, the number
    ///   `10.0` for `1e1`, and the text `"5"`;
    /// - the exit class is refused as `` expected a whole number from 1 to 7, not the
    ///   number `8` ``.
    #[test]
    fn a_whole_number_is_read_in_its_range_and_written_with_no_fraction() {
        let timeout = |number: &str| {
            said::<Leaf>(&format!(
                r#"{{"path":"describe","description":"d","template":"t","parameters":{{}},"result":{{}},"examples":[],"effect":"read","errors":[],"timeout_seconds":{number}}}"#
            ))
        };
        for (number, came) in [
            ("0", "the number `0`"),
            ("-1", "the number `-1`"),
            ("4294967296", "the number `4294967296`"),
            ("5.0", "the number `5.0`"),
            ("1e1", "the number `10.0`"),
            (r#""5""#, "the text \"5\""),
        ] {
            assert_eq!(
                timeout(number),
                format!("expected a whole number from 1 to 4294967295, not {came}")
            );
        }
        assert_eq!(
            said::<Description>(r#"{"code":{"name":"usage","exit_class":8,"meaning":"m"}}"#),
            "expected a whole number from 1 to 7, not the number `8`"
        );
    }
}
