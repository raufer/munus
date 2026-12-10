// SPDX-License-Identifier: Apache-2.0
//! The registry of reasons: every refusal that a command can give, in one closed list.
//!
//! A reason is added by a change to this file and one to `refusal.rs`: a
//! member of [`Reason`], its place in [`Reason::ALL`] and an arm in each
//! `match` below, which the compiler then asks for, here; and its constructor
//! on [`Refusal`](crate::Refusal), beside the others, there. The tests of
//! this module hold that the list is whole, that no two members share a
//! name, that each member's description in the schema is its message, and
//! that each constructor gives the details its reason declares.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Code, Open};

/// A refusal that the plane can give, spelt on the wire as its name.
///
/// Each member has exactly one [`Code`], which sets the exit class, and carries
/// what its reference page and `describe <reason>` print: its message, its usual
/// causes, its fix and the keys of its details. The texts are the plane's own,
/// and a fix never repeats its message. On the wire a reason travels as an
/// [`Open<Reason>`](crate::Open), so that a client keeps one it does not know,
/// and a later version adds members.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, Reason};
///
/// let reason = Reason::UnknownName;
/// assert_eq!(reason.name(), "unknown_name");
/// assert_eq!(reason.code(), Code::NotFound);
/// assert!(Reason::ALL.contains(&reason));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Reason {
    /// No command of the tree has this path.
    UnknownCommand,
    /// The command takes no option of this name.
    UnknownOption,
    /// An option that the command requires is not given.
    MissingOption,
    /// An option's value is not of the type that the option takes.
    InvalidValue,
    /// The command was called in a form that it does not take.
    InvalidUsage,
    /// No path of the tree and no registered name is the one that was asked about.
    UnknownName,
    /// The command did not finish within the time that its leaf allows.
    TimedOut,
    /// A setting's value is not one that the setting takes.
    InvalidSetting,
    /// The program met a fault of its own, and what was asked may or may not have been done.
    InternalError,
    /// Another act of the author is recorded under the act's id.
    IdConflict,
    /// A message would pass the limit on exchanges between two parties.
    Pair,
    /// The act or the pull named a turn that has ended.
    TurnEnded,
    /// A message would repeat one from the same seat to the same address that is still unattended.
    Repeat,
    /// The act's principal does not attend the seat it is made as, or does not hold the hold it names.
    NotHolder,
}

impl Reason {
    /// Every member of the registry, in the order of the sum.
    ///
    /// # Examples
    ///
    /// ```
    /// let names: Vec<&str> = munus_wire::Reason::ALL.iter().map(|reason| reason.name()).collect();
    /// assert!(names.contains(&"unknown_command"));
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::UnknownCommand,
        Self::UnknownOption,
        Self::MissingOption,
        Self::InvalidValue,
        Self::InvalidUsage,
        Self::UnknownName,
        Self::TimedOut,
        Self::InvalidSetting,
        Self::InternalError,
        Self::IdConflict,
        Self::Pair,
        Self::TurnEnded,
        Self::Repeat,
        Self::NotHolder,
    ];

    /// Returns the reason's name, which is how it is spelt on the wire.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Reason::MissingOption.name(), "missing_option");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::UnknownCommand => "unknown_command",
            Self::UnknownOption => "unknown_option",
            Self::MissingOption => "missing_option",
            Self::InvalidValue => "invalid_value",
            Self::InvalidUsage => "invalid_usage",
            Self::UnknownName => "unknown_name",
            Self::TimedOut => "timed_out",
            Self::InvalidSetting => "invalid_setting",
            Self::InternalError => "internal_error",
            Self::IdConflict => "id_conflict",
            Self::Pair => "pair",
            Self::TurnEnded => "turn_ended",
            Self::Repeat => "repeat",
            Self::NotHolder => "not_holder",
        }
    }

    /// Returns the code a refusal for this reason carries, which sets its exit class.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Reason};
    ///
    /// assert_eq!(Reason::UnknownCommand.code(), Code::Usage);
    /// ```
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            Self::UnknownCommand
            | Self::UnknownOption
            | Self::MissingOption
            | Self::InvalidValue
            | Self::InvalidUsage
            | Self::InvalidSetting => Code::Usage,
            Self::UnknownName => Code::NotFound,
            Self::TimedOut => Code::Transient,
            Self::InternalError => Code::Generic,
            Self::IdConflict | Self::Pair | Self::TurnEnded | Self::Repeat | Self::NotHolder => {
                Code::Refused
            }
        }
    }

    /// Returns what happened, as a refusal for this reason says it; it is also what the reason means.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(
    ///     munus_wire::Reason::MissingOption.message(),
    ///     "An option that the command requires is not given.",
    /// );
    /// ```
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::UnknownCommand => "No command of the tree has this path.",
            Self::UnknownOption => "The command takes no option of this name.",
            Self::MissingOption => "An option that the command requires is not given.",
            Self::InvalidValue => "An option's value is not of the type that the option takes.",
            Self::InvalidUsage => "The command was called in a form that it does not take.",
            Self::UnknownName => {
                "No path of the tree and no registered name is the one that was asked about."
            }
            Self::TimedOut => "The command did not finish within the time that its leaf allows.",
            Self::InvalidSetting => "A setting's value is not one that the setting takes.",
            Self::InternalError => {
                "The program met a fault of its own, and what was asked may or may not have been done."
            }
            Self::IdConflict => "Another act of the author is recorded under the act's id.",
            Self::Pair => "A message would pass the limit on exchanges between two parties.",
            Self::TurnEnded => "The act or the pull named a turn that has ended.",
            Self::Repeat => {
                "A message would repeat one from the same seat to the same address that is still unattended."
            }
            Self::NotHolder => {
                "The act's principal does not attend the seat it is made as, or does not hold the hold it names."
            }
        }
    }

    /// Returns the usual causes of the reason, for its reference page.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Reason::UnknownOption.causes().ends_with('.'));
    /// ```
    #[must_use]
    pub const fn causes(self) -> &'static str {
        match self {
            Self::UnknownCommand => {
                "A word of the path is misspelt, or the command belongs to another version of `munus`."
            }
            Self::UnknownOption => {
                "The option is misspelt, or it belongs to another command or another version of `munus`."
            }
            Self::MissingOption => {
                "The command was called without one of the options that its template requires."
            }
            Self::InvalidValue => {
                "The value has another type, lies outside the option's range, or is not one of the values that the option allows."
            }
            Self::InvalidUsage => {
                "Two options that exclude each other are given together, an option is given twice, or a value is given where the command takes none."
            }
            Self::UnknownName => {
                "The name or the path is misspelt, or it belongs to another version of `munus`."
            }
            Self::TimedOut => {
                "The plane, or a part of it that the command waits on, answered slowly, or the work asked for takes longer than the leaf's `timeout_seconds`."
            }
            Self::InvalidSetting => {
                "The variable or the settings file gives a value that is misspelt, or that belongs to another version of `munus`."
            }
            Self::InternalError => {
                "A fault of the program: a result that it could not write, or work that it could not start."
            }
            Self::IdConflict => {
                "The client made a second act under the id of an earlier one, or sent an earlier act again with a field changed."
            }
            Self::Pair => {
                "The seat the act is made as and the party it is sent to have exchanged, in either direction, as many messages as the limit for a pair allows in its window, twenty in a day by default: two agents that always reply to each other meet it."
            }
            Self::TurnEnded => {
                "The turn was ended by `attend`, it stayed open past its time, one hour by default, or the registration that pulled it ended or started again."
            }
            Self::Repeat => {
                "The client sent a message again under another id, after an answer it did not get or in a loop, while the first, with content of the same digest about the same fact, or about none, still waits unattended at the address, within the window of the guard on repeats, a day by default."
            }
            Self::NotHolder => {
                "The registration by which the principal attended the seat ended, by its release, its term or its lease, or was never taken; a principal other than the scope's owner made the act as `owner`, or the owner made as `owner` an act that only a seat makes, such as a `send`; or the hold the act names is another's, or has ended."
            }
        }
    }

    /// Returns what to do, as an instruction; the fix of a refusal for this reason.
    ///
    /// # Examples
    ///
    /// ```
    /// let reason = munus_wire::Reason::InvalidValue;
    /// assert_ne!(reason.fix(), reason.message());
    /// ```
    #[must_use]
    pub const fn fix(self) -> &'static str {
        match self {
            Self::UnknownCommand => {
                "Run a command that the next actions give: the nearest paths of the tree or, where none is near, the command that lists the tree."
            }
            Self::UnknownOption => {
                "Use an option that the command's `--help` lists; the next actions give the nearest ones or, where none is near, that `--help`."
            }
            Self::MissingOption => {
                "Give the option that `details` names, with a value of the type that the command's `--help` states."
            }
            Self::InvalidValue => {
                "Give the option a value of the type that the command's `--help` states for it."
            }
            Self::InvalidUsage => {
                "Call the command in the form that its template shows, which its `--help` prints."
            }
            Self::UnknownName => {
                "Run a command that the next actions give: a description of the nearest valid names or, where none is near, the command that lists what exists."
            }
            Self::TimedOut => {
                "Run the same command again: the next actions give it, as it was called."
            }
            Self::InvalidSetting => {
                "Set the setting to one of the values that `expected` gives, or unset it."
            }
            Self::InternalError => {
                "Run the same command again, once; if the refusal repeats, report it with the note that the program wrote on its standard error."
            }
            Self::IdConflict => {
                "Make each act under an id of its own, and send a retry exactly as the act was first sent."
            }
            Self::Pair => {
                "Send again once the window holds fewer exchanges, or end the loop; the space's owner may set another limit for a pair."
            }
            Self::TurnEnded => {
                "Open another turn by a pull that names a turn not named before, and name that turn from then on."
            }
            Self::Repeat => {
                "Retry under the first message's id, exactly as it was first sent, which is answered as recorded; or wait until it is attended, or say something else."
            }
            Self::NotHolder => {
                "Take the seat the act is made as, then make the act again; or make it as a seat that the principal attends, naming a hold of its own."
            }
        }
    }

    /// Returns the keys that the details of a refusal for this reason carry, each with its meaning, in order.
    ///
    /// The nearest valid values are not among them: they ride the next actions.
    ///
    /// # Examples
    ///
    /// ```
    /// let keys: Vec<&str> = munus_wire::Reason::InvalidValue.details().iter().map(|(key, _)| *key).collect();
    /// assert_eq!(keys, ["option", "value", "expected"]);
    /// ```
    #[must_use]
    pub const fn details(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::UnknownCommand => &[("command", "The command, as it was called.")],
            Self::UnknownOption => &[("option", "The option, as it was given.")],
            Self::MissingOption => &[("option", "The option that the command requires.")],
            Self::InvalidValue => &[
                ("option", "The option whose value was refused."),
                ("value", "The value, as it was given."),
                ("expected", "The type of value that the option takes."),
            ],
            Self::InvalidUsage => &[(
                "usage",
                "The form that the command takes, as its template writes it.",
            )],
            Self::UnknownName => &[("name", "The name or the path, as it was asked about.")],
            Self::InvalidSetting => &[
                (
                    "setting",
                    "The setting, as it is named, such as `MUNUS_OUTPUT`.",
                ),
                ("value", "The value, as it was set."),
                ("expected", "The values that the setting takes."),
            ],
            Self::TimedOut
            | Self::InternalError
            | Self::IdConflict
            | Self::Pair
            | Self::TurnEnded
            | Self::Repeat
            | Self::NotHolder => &[],
        }
    }
}

impl<'de> Deserialize<'de> for Open<Reason> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::Reason;
    use crate::{Code, Name, Refusal, Text};

    /// Returns `text` as a [`Text`].
    fn text(text: &str) -> Text {
        Text::new(text).unwrap()
    }

    /// Every text of the registry is a `Text`, and every declared key a `Name`.
    ///
    /// Scenario: every reason of `Reason::ALL`, with its message, its causes, its fix
    /// and the keys of its details with their meanings; and every code of
    /// `Code::ALL`, with its meaning.
    ///
    /// Expected behavior:
    /// - each reason's message, causes and fix is a `Text`;
    /// - each declared key is a `Name`, and its meaning a `Text`;
    /// - each code's meaning is a `Text`.
    #[test]
    fn every_text_of_the_registry_is_a_text_and_every_declared_key_a_name() {
        for reason in Reason::ALL {
            for registered in [reason.message(), reason.causes(), reason.fix()] {
                assert!(Text::new(registered).is_ok(), "{reason:?}");
            }
            for (key, meaning) in reason.details() {
                assert!(
                    Name::new(key).is_ok() && Text::new(meaning).is_ok(),
                    "{reason:?}"
                );
            }
        }
        for code in Code::ALL {
            assert!(Text::new(code.meaning()).is_ok(), "{code:?}");
        }
    }

    /// The members of the sum as its derived schema lists them, each with its
    /// description: every member that the compiler knows, whether or not
    /// [`Reason::ALL`] holds it.
    fn members_in_the_schema() -> Vec<(String, String)> {
        let schema = serde_json::to_value(schemars::schema_for!(Reason)).unwrap();
        schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|member| {
                let name = member["const"].as_str().unwrap().to_owned();
                let description = member["description"].as_str().unwrap().to_owned();
                (name, description)
            })
            .collect()
    }

    /// A refusal made by each reason's constructor, by a match that the
    /// compiler holds whole.
    fn made(reason: Reason) -> Refusal {
        match reason {
            Reason::UnknownCommand => Refusal::unknown_command(&text("c")),
            Reason::UnknownOption => Refusal::unknown_option(&text("o")),
            Reason::MissingOption => Refusal::missing_option(&text("o")),
            Reason::InvalidValue => Refusal::invalid_value(&text("o"), &text("v"), &text("e")),
            Reason::InvalidUsage => Refusal::invalid_usage(&text("u")),
            Reason::UnknownName => Refusal::unknown_name(&text("n")),
            Reason::TimedOut => Refusal::timed_out(),
            Reason::InvalidSetting => Refusal::invalid_setting(&text("s"), &text("v"), &text("e")),
            Reason::InternalError => Refusal::internal_error(),
            Reason::IdConflict => Refusal::id_conflict(&text("t")),
            Reason::Pair => Refusal::pair(),
            Reason::TurnEnded => Refusal::turn_ended(),
            Reason::Repeat => Refusal::repeat(),
            Reason::NotHolder => Refusal::not_holder(),
        }
    }

    /// `Reason::ALL` holds every member of the sum once, in the sum's order.
    ///
    /// Scenario: the names of `Reason::ALL`, beside the members of the sum as the
    /// schema derived from `Reason` lists them, which are every member the compiler
    /// knows.
    ///
    /// Expected behavior:
    /// - the two lists are equal, name for name and in order.
    #[test]
    fn the_list_holds_every_member_of_the_sum_once_and_in_its_order() {
        let listed: Vec<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
        let in_the_schema: Vec<String> = members_in_the_schema()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(listed, in_the_schema);
    }

    /// No two reasons share a name.
    ///
    /// Scenario: the members of `Reason` as the schema derived from it lists them.
    ///
    /// Expected behavior:
    /// - no name is given twice.
    #[test]
    fn no_two_reasons_share_a_name() {
        let names: Vec<String> = members_in_the_schema()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let distinct: BTreeSet<&String> = names.iter().collect();
        assert_eq!(
            distinct.len(),
            names.len(),
            "a name is given twice: {names:?}"
        );
    }

    /// Each reason's description in the schema is its message.
    ///
    /// Scenario: each reason of `Reason::ALL`, beside the member at its place in the
    /// schema derived from `Reason`.
    ///
    /// Expected behavior:
    /// - each member's description is its reason's message.
    #[test]
    fn each_member_s_description_in_the_schema_is_its_message() {
        for (reason, (_, description)) in Reason::ALL.iter().zip(members_in_the_schema()) {
            assert_eq!(description, reason.message(), "{reason:?}");
        }
    }

    /// A reason is spelt on the wire as its name.
    ///
    /// Scenario: every reason of `Reason::ALL`, written as JSON and read back.
    ///
    /// Expected behavior:
    /// - each is written as the text of its name;
    /// - each is read back as the same reason.
    #[test]
    fn a_reason_is_spelt_on_the_wire_as_its_name() {
        for reason in Reason::ALL {
            let spelt = serde_json::to_value(reason).unwrap();
            assert_eq!(spelt, reason.name(), "{reason:?}");
            let read: Reason = serde_json::from_value(spelt).unwrap();
            assert_eq!(read, *reason);
        }
    }

    /// Each reason has its one code.
    ///
    /// Scenario: every reason of `Reason::ALL`, with its code.
    ///
    /// Expected behavior:
    /// - the fourteen reasons have, in order: `unknown_command`, `unknown_option`,
    ///   `missing_option`, `invalid_value` and `invalid_usage` the code `usage`;
    ///   `unknown_name` the code `not_found`; `timed_out` the code `transient`;
    ///   `invalid_setting` the code `usage`; `internal_error` the code
    ///   `generic`; and the plane's `id_conflict`, `pair`, `turn_ended`,
    ///   `repeat` and `not_holder` the code `refused`.
    #[test]
    fn each_reason_has_its_one_code() {
        let pairs: Vec<(&str, Code)> = Reason::ALL
            .iter()
            .map(|reason| (reason.name(), reason.code()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("unknown_command", Code::Usage),
                ("unknown_option", Code::Usage),
                ("missing_option", Code::Usage),
                ("invalid_value", Code::Usage),
                ("invalid_usage", Code::Usage),
                ("unknown_name", Code::NotFound),
                ("timed_out", Code::Transient),
                ("invalid_setting", Code::Usage),
                ("internal_error", Code::Generic),
                ("id_conflict", Code::Refused),
                ("pair", Code::Refused),
                ("turn_ended", Code::Refused),
                ("repeat", Code::Refused),
                ("not_holder", Code::Refused),
            ]
        );
    }

    /// Each reason's constructor gives the details its reason declares, and the
    /// registry's texts.
    ///
    /// Scenario: a refusal made by the constructor of each reason of `Reason::ALL`,
    /// each given texts of one letter, through a match that the compiler holds whole.
    ///
    /// Expected behavior:
    /// - the refusal's details hold its reason's declared keys, in their order, then
    ///   those its constructor names beyond them, `recorded` for `id_conflict`
    ///   alone, and no other;
    /// - the refusal's code is its reason's;
    /// - the refusal's message and fix are its reason's.
    #[test]
    fn each_constructor_gives_the_details_its_reason_declares_and_the_registry_s_texts() {
        for reason in Reason::ALL {
            let refusal = made(*reason);
            let keys: Vec<&String> = refusal.details().keys().collect();
            let mut carried: Vec<&str> = reason.details().iter().map(|(key, _)| *key).collect();
            if *reason == Reason::IdConflict {
                carried.push("recorded");
            }
            assert_eq!(keys, carried, "{reason:?}");
            assert_eq!(refusal.code(), reason.code());
            assert_eq!(
                (refusal.message(), refusal.fix()),
                (reason.message(), reason.fix())
            );
        }
    }

    /// A reason's fix never repeats its message.
    ///
    /// Scenario: every reason of `Reason::ALL`, with its message and its fix.
    ///
    /// Expected behavior:
    /// - neither text holds the other.
    #[test]
    fn a_fix_never_repeats_its_message() {
        for reason in Reason::ALL {
            let (message, fix) = (reason.message(), reason.fix());
            assert!(
                !message.contains(fix) && !fix.contains(message),
                "{reason:?} repeats its message in its fix",
            );
        }
    }
}
