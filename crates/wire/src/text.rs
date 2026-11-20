// SPDX-License-Identifier: Apache-2.0
//! The texts whose spelling the wire binds, each a type that holds no other: one home for the rule, which the reader and every writer use.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Error;

/// Defines a text whose spelling `check` holds, read and written as a string.
macro_rules! constrained {
    ($(#[$doc:meta])* $name:ident, $sample:literal, $what:literal, $check:expr, $error:expr, $schema:tt) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// Returns the text, or the [`Error`] that says why it is not one.
            ///
            /// # Errors
            ///
            /// The error names the rule that the text breaks.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("let text = munus_wire::", stringify!($name), "::new(", stringify!($sample), ")?;")]
            #[doc = concat!("assert_eq!(text.as_str(), ", stringify!($sample), ");")]
            /// # Ok::<(), munus_wire::Error>(())
            /// ```
            pub fn new(text: &str) -> Result<Self, Error> {
                let check: fn(&str) -> bool = $check;
                if check(text) { Ok(Self(text.to_owned())) } else { Err($error) }
            }

            /// Returns the text.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("let text = munus_wire::", stringify!($name), "::new(", stringify!($sample), ")?;")]
            #[doc = concat!("assert_eq!(text.to_string(), ", stringify!($sample), ");")]
            /// # Ok::<(), munus_wire::Error>(())
            /// ```
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = crate::expect::string(deserializer, $what)?;
                Self::new(&text).map_err(D::Error::custom)
            }
        }

        impl JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> Cow<'static, str> {
                Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!($schema)
            }
        }
    };
}

constrained!(
    /// A text that holds at least one character.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Text::new("Describes a name.")?.as_str(), "Describes a name.");
    /// assert_eq!(munus_wire::Text::new(""), Err(munus_wire::Error::EmptyText));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    Text,
    "Describes a name.",
    "a text",
    |text| !text.is_empty(),
    Error::EmptyText,
    { "type": "string", "minLength": 1 }
);

constrained!(
    /// A path of the command tree: lower-case words of letters, digits and hyphens, each starting with a letter, one space apart.
    ///
    /// The pattern binds the whole text, so a newline at its end is refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Error, Path};
    ///
    /// assert_eq!(Path::new("task cancel")?.as_str(), "task cancel");
    /// assert_eq!(Path::new("task  cancel"), Err(Error::NotAPath));
    /// assert_eq!(Path::new("describe\n"), Err(Error::NotAPath));
    /// # Ok::<(), Error>(())
    /// ```
    Path,
    "task cancel",
    "a path",
    |text| text.split(' ').all(|word| is_word(word, '-')),
    Error::NotAPath,
    { "type": "string", "pattern": Path::PATTERN }
);

constrained!(
    /// A member's name: lower-case letters, digits and underscores, starting with a letter.
    ///
    /// Every name on the wire is spelt so: a reason, an effect, a key of the
    /// things that `describe` describes, and a key of a reason's details,
    /// known to this version or not.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Name::new("unknown_name")?.as_str(), "unknown_name");
    /// assert_eq!(munus_wire::Name::new("Unknown-Name"), Err(munus_wire::Error::NotAName));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    Name,
    "unknown_name",
    "a member's name",
    |text| is_word(text, '_'),
    Error::NotAName,
    { "type": "string", "pattern": Name::PATTERN }
);

constrained!(
    /// A section of the specification, as it writes one: `§` and its numbers, one dot apart, such as `§4.6`, or an appendix, the word `Appendix` and one capital letter, such as `Appendix B`.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Section::new("§4.6")?.as_str(), "§4.6");
    /// assert_eq!(munus_wire::Section::new("Appendix B")?.as_str(), "Appendix B");
    /// assert_eq!(munus_wire::Section::new("4.6"), Err(munus_wire::Error::NotASection));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    Section,
    "§4.6",
    "a section",
    |text| {
        let numbered = text.strip_prefix('§').is_some_and(|numbers| {
            numbers
                .split('.')
                .all(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        });
        let appendix = text
            .strip_prefix("Appendix ")
            .is_some_and(|letter| letter.len() == 1 && letter.bytes().all(|byte| byte.is_ascii_uppercase()));
        numbered || appendix
    },
    Error::NotASection,
    { "type": "string", "pattern": Section::PATTERN }
);

impl Path {
    /// The pattern of a path, as a schema writes it.
    pub const PATTERN: &'static str = "^[a-z][a-z0-9-]*( [a-z][a-z0-9-]*)*$";
}

impl Name {
    /// The pattern of a member's name, as a schema writes it.
    pub const PATTERN: &'static str = "^[a-z][a-z0-9_]*$";
}

impl Section {
    /// The pattern of a section, as a schema writes it.
    pub const PATTERN: &'static str = "^(§[0-9]+(\\.[0-9]+)*|Appendix [A-Z])$";
}

impl Text {
    /// Returns a text of the registry, which a test holds to be no empty one.
    pub(crate) fn registered(text: &'static str) -> Self {
        Self(text.to_owned())
    }
}

impl Name {
    /// Returns a name of the registry, which a test holds to be spelt as one.
    pub(crate) fn registered(text: &'static str) -> Self {
        Self(text.to_owned())
    }
}

/// Whether `word` starts with a lower-case letter and goes on with lower-case
/// letters, digits and `joiner`.
fn is_word(word: &str, joiner: char) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|next| next.is_ascii_lowercase() || next.is_ascii_digit() || next == joiner)
}

#[cfg(test)]
mod tests {
    use super::{Name, Path, Section, Text};

    /// A path is lower-case words, one space apart.
    ///
    /// Scenario: four paths in the form, among them a word with a hyphen and a digit,
    /// `kit-2 run`; and nine that are not: the empty text, two spaces apart, a space
    /// before or after, a capital, a digit first, an underscore, a hyphen first and a
    /// newline at the end.
    ///
    /// Expected behavior:
    /// - each path in the form is a `Path`;
    /// - each of the others is refused.
    #[test]
    fn a_path_is_lower_case_words_one_space_apart() {
        for path in ["describe", "task cancel", "kit-2 run", "a1"] {
            assert!(Path::new(path).is_ok(), "{path}");
        }
        for path in [
            "",
            "task  cancel",
            " task",
            "task ",
            "Task",
            "1task",
            "task_cancel",
            "-x",
            "describe\n",
        ] {
            assert!(Path::new(path).is_err(), "{path}");
        }
    }

    /// A name is lower-case letters, digits and underscores, from a letter.
    ///
    /// Scenario: three names in the form, and eight that are not: the empty text,
    /// capitals, an underscore first, a digit first, a hyphen, a space, a letter
    /// outside ASCII and a newline at the end.
    ///
    /// Expected behavior:
    /// - each name in the form is a `Name`;
    /// - each of the others is refused.
    #[test]
    fn a_name_is_lower_case_letters_digits_and_underscores_from_a_letter() {
        for name in ["unknown_name", "a", "a_2"] {
            assert!(Name::new(name).is_ok(), "{name}");
        }
        for name in ["", "Bad_Usage", "_a", "2a", "a-b", "a b", "é", "a\n"] {
            assert!(Name::new(name).is_err(), "{name}");
        }
    }

    /// A section is the sign `§` and its numbers, or `Appendix` and its letter.
    ///
    /// Scenario: five sections in the form, from `§3` to `§10.3.2`, `Appendix B` and
    /// `Appendix Z`; and sixteen that are not: the empty text, the sign alone or
    /// missing, a number missing after or before a dot, a comma, a letter after the
    /// sign, an appendix with no letter, with a space and no letter, with a
    /// lower-case letter, two letters, a letter outside ASCII or two spaces,
    /// `appendix` in lower case, and a newline at the end of each form.
    ///
    /// Expected behavior:
    /// - each section in the form is a `Section`;
    /// - each of the others is refused.
    #[test]
    fn a_section_is_the_sign_and_its_numbers_or_an_appendix_and_its_letter() {
        for section in ["§4.6", "§3", "§10.3.2", "Appendix B", "Appendix Z"] {
            assert!(Section::new(section).is_ok(), "{section}");
        }
        for section in [
            "",
            "§",
            "4.6",
            "§4.",
            "§.6",
            "§4,6",
            "§a",
            "§4.6\n",
            "Appendix",
            "Appendix ",
            "Appendix b",
            "Appendix BC",
            "Appendix B\n",
            "appendix B",
            "Appendix  B",
            "Appendix É",
        ] {
            assert!(Section::new(section).is_err(), "{section}");
        }
    }

    /// A text holds a character, and is read only as its rule says.
    ///
    /// Scenario: the empty text, made and read; the text `"Task"`, read as a path;
    /// and the text `a`, written.
    ///
    /// Expected behavior:
    /// - `Text::new` refuses the empty text;
    /// - the reader refuses the empty text;
    /// - the reader refuses `"Task"` as a path, which starts with a capital;
    /// - `a` is written as `"a"`.
    #[test]
    fn a_text_holds_a_character_and_is_read_as_its_rule_says() {
        assert!(Text::new("").is_err());
        assert!(serde_json::from_str::<Text>(r#""""#).is_err());
        assert!(serde_json::from_str::<Path>(r#""Task""#).is_err());
        assert_eq!(
            serde_json::to_string(&Text::new("a").unwrap()).unwrap(),
            r#""a""#
        );
    }
}
