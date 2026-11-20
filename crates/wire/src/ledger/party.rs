// SPDX-License-Identifier: Apache-2.0
//! Who made an act: the capacity it was made in, and an entry's author.

// jscpd:ignore-start: a sum read as an object of one key needs the imports that `Description` needs
use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::value::MapAccessDeserializer;
use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::expect::{self, Kind, Plain};
// jscpd:ignore-end
use crate::{Name, Text, Unknown};

/// What an act is made in beside the seat it is made as: another seat that seat holds, or a grant made to it (§2).
///
/// On the wire it is an object of one key, `seat` or `grant`, whose value is
/// the seat or the grant. A later version may add a key: this one keeps a key
/// it does not know, as an [`Unknown<Capacity>`], with its value as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{Capacity, Text};
///
/// let capacity: Capacity = serde_json::from_str(r#"{"seat":"lock/r"}"#)?;
/// assert_eq!(capacity, Capacity::Seat(Text::new("lock/r")?));
/// assert_eq!(serde_json::to_string(&Capacity::Grant(Text::new("g1")?))?, r#"{"grant":"g1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Capacity {
    /// A seat that the seat acted as holds.
    Seat(Text),
    /// A grant made to the seat acted as.
    Grant(Text),
    /// A capacity that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Capacity {
    /// The key of a seat.
    pub const SEAT: &'static str = "seat";
    /// The key of a grant.
    pub const GRANT: &'static str = "grant";
    /// Every key that this version knows.
    pub const KEYS: [&'static str; 2] = [Self::SEAT, Self::GRANT];
}

impl Serialize for Capacity {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Self::Seat(seat) => map.serialize_entry(Self::SEAT, seat)?,
            Self::Grant(grant) => map.serialize_entry(Self::GRANT, grant)?,
            Self::Unknown(key, value) => map.serialize_entry(key, value)?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Capacity {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(Capacities, &[Kind::Object]))
    }
}

/// Reads a capacity: an object of one key.
struct Capacities;

impl<'de> Visitor<'de> for Capacities {
    type Value = Capacity;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a capacity, which is a JSON object of one key")
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Capacity, A::Error> {
        let one = "a capacity holds one key, `seat` or `grant`";
        crate::open::one_key(access, one, |key, access| {
            Ok(match key.as_str() {
                Capacity::SEAT => Capacity::Seat(access.next_value()?),
                Capacity::GRANT => Capacity::Grant(access.next_value()?),
                _ => {
                    let name = Unknown::read(key).map_err(A::Error::custom)?;
                    Capacity::Unknown(name, access.next_value()?)
                }
            })
        })
    }
}

impl JsonSchema for Capacity {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Capacity")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let text = generator.subschema_for::<Text>();
        crate::open::keyed_schema(
            "What an act is made in beside the seat it is made as: an object of one key, `seat` or `grant`.",
            Self::KEYS
                .into_iter()
                .map(|key| (key, text.clone()))
                .collect(),
            &Self::KEYS,
        )
    }
}

/// Who made an entry (§1.1, `author`): a principal, the seat it acted as and the capacity it named; or the plane, for a reaction of the plane.
///
/// On the wire the plane is the text `plane`, and a principal's act an
/// object. A later version may add another kind of author, spelt as a
/// [`Name`]: this one keeps its text, as an [`Unknown<Author>`].
///
/// # Examples
///
/// ```
/// use munus_wire::{Author, Text};
///
/// assert_eq!(serde_json::to_string(&Author::Plane)?, r#""plane""#);
/// let party: Author = serde_json::from_str(r#"{"principal":"bo","seat":"agent/bo"}"#)?;
/// assert_eq!(party, Author::Party { principal: Text::new("bo")?, seat: Text::new("agent/bo")?, capacity: None });
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Author {
    /// The plane, for a reaction of the plane (§8.2).
    Plane,
    /// A principal, acting as an agent's seat (§2).
    Party {
        /// The principal, by its opaque name.
        principal: Text,
        /// The agent's seat it acted as.
        seat: Text,
        /// The capacity it named, where it named one.
        capacity: Option<Capacity>,
    },
    /// A kind of author that this version does not know, by its text.
    Unknown(Unknown<Self>),
}

impl Author {
    /// The text of the plane.
    pub const PLANE: &'static str = "plane";
}

/// A principal's act, as it travels.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Party")]
struct Party {
    /// The principal, by its opaque name.
    principal: Text,
    /// The agent's seat it acted as.
    seat: Text,
    /// The capacity it named, where it named one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Capacity")]
    capacity: Option<Capacity>,
}

impl Serialize for Author {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Plane => serializer.serialize_str(Self::PLANE),
            Self::Party {
                principal,
                seat,
                capacity,
            } => Party {
                principal: principal.clone(),
                seat: seat.clone(),
                capacity: capacity.clone(),
            }
            .serialize(serializer),
            Self::Unknown(text) => text.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Author {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(Authors, &[Kind::Text, Kind::Object]))
    }
}

/// Reads an author: the text `plane`, the text of a kind this version does not know, or a principal's object.
struct Authors;

impl<'de> Visitor<'de> for Authors {
    type Value = Author;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an author, which is the text \"plane\" or a JSON object")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Author, E> {
        if text == Author::PLANE {
            Ok(Author::Plane)
        } else {
            Unknown::read(text.to_owned())
                .map(Author::Unknown)
                .map_err(E::custom)
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Author, A::Error> {
        let party = Party::deserialize(MapAccessDeserializer::new(access))?;
        Ok(Author::Party {
            principal: party.principal,
            seat: party.seat,
            capacity: party.capacity,
        })
    }
}

impl JsonSchema for Author {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Author")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "Who made an entry: the text `plane`, or a principal, the seat it acted as and the capacity it named.",
            "anyOf": [
                { "oneOf": [
                    { "type": "string", "const": Self::PLANE },
                    generator.subschema_for::<Party>()
                ] },
                { "type": "string", "pattern": Name::PATTERN }
            ]
        })
    }
}
