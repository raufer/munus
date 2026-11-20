// SPDX-License-Identifier: Apache-2.0
//! An act, as a client sends it, and the act's digest.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ledger::content::check_numbers;
use crate::ledger::digest::{self, Digest};
use crate::{ActName, Capacity, Content, Error, Natural, Open, Text, expect};

/// An act, as its author's client sends it (§7, §8.1).
///
/// Its fields are the id its client made before it sent it, the word of
/// the act, the seat it is made as, the capacity it names, the generation it
/// read of the fact it moves, what it states, in order and then by name, and
/// its content. Every value of `declared` is free, as is `content`: each
/// whole number in them lies within ±9007199254740991, and a number of 64
/// bits, a typed field's value among them, travels as a string.
///
/// # Examples
///
/// ```
/// use munus_wire::{Act, ActName, Content, Text};
/// use serde_json::json;
///
/// let mut act = Act::new(Text::new("a1")?, ActName::Send, Text::new("agent/bo")?);
/// act.declared = vec![json!("agent/cy"), json!(["deadline", "1209600"])];
/// act.content = Some(Content::new(json!("A quote, please.")));
/// let line = serde_json::to_string(&act)?;
/// assert_eq!(line, r#"{"id":"a1","act":"send","seat":"agent/bo","declared":["agent/cy",["deadline","1209600"]],"content":"A quote, please."}"#);
/// assert_eq!(serde_json::from_str::<Act>(&line)?, act);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "ActLine")]
#[non_exhaustive]
pub struct Act {
    /// The id its author's client made before it sent the act, scoped to its author (§9, clause 3).
    pub id: Text,
    /// The act: one word of §7's closed set.
    pub act: Open<ActName>,
    /// The agent's seat it is made as (§2).
    pub seat: Text,
    /// The capacity it names, where it names one (§2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<Capacity>,
    /// The generation it read of the fact it moves, where it moves one (§7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation: Option<Natural>,
    /// What it states: each value it stated, in the act's own order, then each pair of a name and its value, in the order of the names (§1.1).
    pub declared: Vec<Value>,
    /// Its content, which the plane never interprets, where it has one (§1.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Content>,
}

/// An act, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Act")]
struct ActLine {
    /// The id its author's client made before it sent the act, scoped to its author (§9, clause 3).
    id: Text,
    /// The act: one word of §7's closed set.
    act: Open<ActName>,
    /// The agent's seat it is made as (§2).
    seat: Text,
    /// The capacity it names, where it names one (§2).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Capacity")]
    capacity: Option<Capacity>,
    /// The generation it read of the fact it moves, where it moves one (§7).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Natural")]
    generation: Option<Natural>,
    /// What it states: each value it stated, in the act's own order, then each pair of a name and its value, in the order of the names (§1.1).
    #[serde(deserialize_with = "expect::list")]
    declared: Vec<Value>,
    /// Its content, which the plane never interprets, where it has one (§1.2).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Content")]
    content: Option<Content>,
}

expect::own_object!(Act, checked ActLine, "an act, which is a JSON object");

impl TryFrom<ActLine> for Act {
    type Error = String;

    fn try_from(line: ActLine) -> Result<Self, String> {
        line.declared.iter().try_for_each(check_numbers)?;
        Ok(Self {
            id: line.id,
            act: line.act,
            seat: line.seat,
            capacity: line.capacity,
            generation: line.generation,
            declared: line.declared,
            content: line.content,
        })
    }
}

/// What an act's digest is taken of: the act under the one key `act`.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The act, without its id.
    act: Parts<'a>,
}

/// Every field of an act but its id, with its content by its digest.
#[derive(Serialize)]
struct Parts<'a> {
    /// The word of the act.
    act: &'a Open<ActName>,
    /// The seat it is made as.
    seat: &'a Text,
    /// The capacity it names.
    #[serde(skip_serializing_if = "Option::is_none")]
    capacity: Option<&'a Capacity>,
    /// The generation it read.
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<&'a Natural>,
    /// What it states.
    declared: &'a [Value],
    /// The digest of its content.
    #[serde(skip_serializing_if = "Option::is_none")]
    content_digest: Option<Digest<Content>>,
}

impl Act {
    /// Returns the act `act`, with the id `id`, made as `seat`, that names no capacity, read no generation, states nothing and has no content.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, Text};
    ///
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, Text::new("agent/bo")?);
    /// assert!(act.declared.is_empty() && act.content.is_none());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn new(id: Text, act: ActName, seat: Text) -> Self {
        Self {
            id,
            act: Open::Known(act),
            seat,
            capacity: None,
            generation: None,
            declared: Vec::new(),
            content: None,
        }
    }

    /// Returns the act's hashed form: `{"act":` and every field of the act but its id, its content replaced by `content_digest`, the content's digest, in the form of RFC 8785, then `}`.
    ///
    /// The digest covers what admission compares for a second act under one
    /// id: "If `p`, as `a`, has an entry under this id with the same digest,
    /// return its recorded outcome […] If the digest differs, refuse"
    /// (§8.1, step 2). The reference model compares every input that the
    /// act's author stated but the id, the principal being part of the key:
    /// `_with_id` of `models/reference/kernel/surface.py` for every act, and
    /// `act_digest` of `judge_send` in `models/reference/kernel/tasks.py` for
    /// a send. The content enters by its digest, so that the act's digest
    /// still holds once `redact` has removed the content.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when `declared` or the content holds a whole number past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, Text};
    ///
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, Text::new("agent/bo")?);
    /// assert_eq!(act.hashed()?, r#"{"act":{"act":"attend","declared":[],"seat":"agent/bo"}}"#);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn hashed(&self) -> Result<String, Error> {
        let content_digest = self.content.as_ref().map(Content::digest).transpose()?;
        digest::hashed(&Wrapped {
            act: Parts {
                act: &self.act,
                seat: &self.seat,
                capacity: self.capacity.as_ref(),
                generation: self.generation.as_ref(),
                declared: &self.declared,
                content_digest,
            },
        })
    }

    /// Returns the act's digest, to which its id is bound (§9, clause 3).
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when `declared` or the content holds a whole number past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, Text};
    ///
    /// let first = Act::new(Text::new("a1")?, ActName::Attend, Text::new("agent/bo")?);
    /// let retry = Act::new(Text::new("a2")?, ActName::Attend, Text::new("agent/bo")?);
    /// assert_eq!(first.digest()?, retry.digest()?);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }
}
