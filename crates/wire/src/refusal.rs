// SPDX-License-Identifier: Apache-2.0
//! A refusal: what an output carries when the command did not do what was asked.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::expect;
use crate::{ExitClass, Open, Reason, Text};

/// The class of a refusal, which sets the command's exit class.
///
/// The sum is closed for good, on the wire too: each code is one exit class
/// but success, and a new code would be a ninth class. No field beside it says
/// whether a retry can help: [`Code::Transient`] is the one code under which it
/// can, and the literal retry is then a next action.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, ExitClass};
///
/// assert_eq!(Code::NotFound.exit_class(), ExitClass::NotFound);
/// assert_eq!(serde_json::to_string(&Code::InvalidInput)?, r#""invalid_input""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// A refusal that no other code describes.
    Generic,
    /// The command was called in a form it does not take.
    Usage,
    /// What the command was asked about does not exist.
    NotFound,
    /// The plane's state or one of its rules refused the act.
    Refused,
    /// The caller is not authenticated.
    Unauthenticated,
    /// The input does not have the shape the command takes.
    InvalidInput,
    /// The command could not finish, and the same call may succeed later.
    Transient,
}

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = expect::string(deserializer, "a code")?;
        Self::ALL
            .into_iter()
            .find(|code| code.name() == name)
            .ok_or_else(|| {
                let names: Vec<String> = Self::ALL
                    .iter()
                    .map(|code| format!("`{}`", code.name()))
                    .collect();
                expect::refuse(
                    &format_args!("a code, one of {}", names.join(", ")),
                    &expect::quoted(&name),
                )
            })
    }
}

impl Code {
    /// Every code, in the order of the exit classes they set.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::ALL.len(), 7);
    /// ```
    pub const ALL: [Self; 7] = [
        Self::Generic,
        Self::Usage,
        Self::NotFound,
        Self::Refused,
        Self::Unauthenticated,
        Self::InvalidInput,
        Self::Transient,
    ];

    /// Returns the code's name, which is how it is spelt on the wire.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::NotFound.name(), "not_found");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Usage => "usage",
            Self::NotFound => "not_found",
            Self::Refused => "refused",
            Self::Unauthenticated => "unauthenticated",
            Self::InvalidInput => "invalid_input",
            Self::Transient => "transient",
        }
    }

    /// Returns what the code means, in a sentence: what its page and `describe <code>` say.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::NotFound.meaning(), "What the command was asked about does not exist.");
    /// ```
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Generic => "A refusal that no other code describes.",
            Self::Usage => "The command was called in a form it does not take.",
            Self::NotFound => "What the command was asked about does not exist.",
            Self::Refused => "The plane's state or one of its rules refused the act.",
            Self::Unauthenticated => "The caller is not authenticated.",
            Self::InvalidInput => "The input does not have the shape the command takes.",
            Self::Transient => "The command could not finish, and the same call may succeed later.",
        }
    }

    /// Returns the exit class that the code sets.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::Usage.exit_class().number(), 2);
    /// ```
    #[must_use]
    pub const fn exit_class(self) -> ExitClass {
        match self {
            Self::Generic => ExitClass::Generic,
            Self::Usage => ExitClass::Usage,
            Self::NotFound => ExitClass::NotFound,
            Self::Refused => ExitClass::Refused,
            Self::Unauthenticated => ExitClass::Unauthenticated,
            Self::InvalidInput => ExitClass::InvalidInput,
            Self::Transient => ExitClass::Transient,
        }
    }
}

/// What an output carries when the command did not do what was asked: its `error`, with the code, the reason, the message and the details, and its `fix`.
///
/// A refusal is made by the constructor of its reason, such as
/// [`Refusal::unknown_option`], which takes the values its details carry, so
/// that its message and its fix are always the plane's own text and its
/// details hold the keys that the reason declares. One read from the wire
/// holds what the line carried: its code is always its reason's, but its
/// message and its fix may be a later version's wording. Its fields are read
/// through methods.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, Open, Reason, Refusal};
///
/// let refusal = Refusal::unknown_option(&munus_wire::Text::new("--tto")?);
/// assert_eq!(refusal.code(), Code::Usage);
/// assert_eq!(refusal.reason(), &Open::Known(Reason::UnknownOption));
/// assert_eq!(refusal.fix(), Reason::UnknownOption.fix());
/// assert_eq!(refusal.details()["option"], "--tto");
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    code: Code,
    reason: Open<Reason>,
    message: Text,
    details: Map<String, Value>,
    fix: Text,
}

impl Refusal {
    /// Returns the refusal for `reason`, with the reason's code, message and
    /// fix, and details that pair each key the reason declares with the value
    /// of `values` at its place.
    pub(crate) fn new(reason: Reason, values: &[&Text]) -> Self {
        Self {
            code: reason.code(),
            reason: Open::Known(reason),
            message: Text::registered(reason.message()),
            details: reason
                .details()
                .iter()
                .zip(values)
                .map(|((key, _), value)| ((*key).to_owned(), Value::from(value.as_str())))
                .collect(),
            fix: Text::registered(reason.fix()),
        }
    }

    /// Returns the message and the fix, as the texts they are.
    pub(crate) const fn texts(&self) -> (&Text, &Text) {
        (&self.message, &self.fix)
    }

    /// Returns the refusal as it came on the wire, part by part.
    pub(crate) const fn read(
        code: Code,
        reason: Open<Reason>,
        message: Text,
        details: Map<String, Value>,
        fix: Text,
    ) -> Self {
        Self {
            code,
            reason,
            message,
            details,
            fix,
        }
    }

    /// Returns the code, which a program branches on.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Refusal::unknown_name(&munus_wire::Text::new("x")?).code(), munus_wire::Code::NotFound);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// Returns the reason, which a program branches on, known to this version or not.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Open, Reason, Refusal};
    ///
    /// let refusal = Refusal::invalid_usage(&munus_wire::Text::new("munus describe <name>")?);
    /// assert_eq!(refusal.reason(), &Open::Known(Reason::InvalidUsage));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn reason(&self) -> &Open<Reason> {
        &self.reason
    }

    /// Returns what happened, for a reader; a program never branches on it.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Refusal::missing_option(&munus_wire::Text::new("--to")?).message().ends_with('.'));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        self.message.as_str()
    }

    /// Returns the facts of the refusal, by name: every value that varies.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_command(&munus_wire::Text::new("clam")?);
    /// assert_eq!(refusal.details()["command"], "clam");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn details(&self) -> &Map<String, Value> {
        &self.details
    }

    /// Returns what to do, as an instruction.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::missing_option(&munus_wire::Text::new("--to")?);
    /// assert_eq!(refusal.fix(), munus_wire::Reason::MissingOption.fix());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn fix(&self) -> &str {
        self.fix.as_str()
    }
}

/// The constructors of a refusal, one for each reason, each taking the values of the keys its reason declares.
///
/// One constructor for each reason, and not one that takes a reason and a map,
/// so that a refusal of a known reason cannot be made with other keys, and no
/// call can fail at run time over them. Each value is a [`Text`], which holds
/// at least one character, as every value of a declared key does.
impl Refusal {
    /// Returns the refusal of a line that called a path that no command of the tree has.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_command(&munus_wire::Text::new("clam take")?);
    /// assert_eq!(refusal.details()["command"], "clam take");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_command(command: &Text) -> Self {
        Self::new(Reason::UnknownCommand, &[command])
    }

    /// Returns the refusal of an option that the command does not take.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_option(&munus_wire::Text::new("--tto")?);
    /// assert_eq!(refusal.details()["option"], "--tto");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_option(option: &Text) -> Self {
        Self::new(Reason::UnknownOption, &[option])
    }

    /// Returns the refusal of a line that leaves out an option that the command requires.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::missing_option(&munus_wire::Text::new("--to")?);
    /// assert_eq!(refusal.details()["option"], "--to");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn missing_option(option: &Text) -> Self {
        Self::new(Reason::MissingOption, &[option])
    }

    /// Returns the refusal of an option's value that is not of the type the option takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Text};
    ///
    /// let refusal = Refusal::invalid_value(&Text::new("--copies")?, &Text::new("two")?, &Text::new("a whole number")?);
    /// assert_eq!(refusal.details()["expected"], "a whole number");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_value(option: &Text, value: &Text, expected: &Text) -> Self {
        Self::new(Reason::InvalidValue, &[option, value, expected])
    }

    /// Returns the refusal of a command called in a form that it does not take.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::invalid_usage(&munus_wire::Text::new("munus describe <name>")?);
    /// assert_eq!(refusal.details()["usage"], "munus describe <name>");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_usage(usage: &Text) -> Self {
        Self::new(Reason::InvalidUsage, &[usage])
    }

    /// Returns the refusal of a `describe` whose name is neither a path of the tree nor a registered name.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_name(&munus_wire::Text::new("unknown_nam")?);
    /// assert_eq!(refusal.details()["name"], "unknown_nam");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_name(name: &Text) -> Self {
        Self::new(Reason::UnknownName, &[name])
    }

    /// Returns the refusal of a command that ran past the time its leaf allows; it declares no key.
    ///
    /// The output's `command` says which leaf, and the leaf's description says
    /// its limit. The output that carries it gives the same command, as it was
    /// called, as a literal next action.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::timed_out();
    /// assert_eq!(refusal.code(), Code::Transient);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn timed_out() -> Self {
        Self::new(Reason::TimedOut, &[])
    }

    /// Returns the refusal of a setting whose value the program does not take, from a variable such as `MUNUS_OUTPUT` or a settings file.
    ///
    /// The mend is in the caller's environment, so its fix names no command.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Text};
    ///
    /// let refusal = Refusal::invalid_setting(&Text::new("MUNUS_OUTPUT")?, &Text::new("yaml")?, &Text::new("`json` or `text`")?);
    /// assert_eq!(refusal.details()["setting"], "MUNUS_OUTPUT");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_setting(setting: &Text, value: &Text, expected: &Text) -> Self {
        Self::new(Reason::InvalidSetting, &[setting, value, expected])
    }

    /// Returns the refusal of a fault of the program itself, so that it still prints its one line; it declares no key.
    ///
    /// Only the program's outermost writer makes it, never a leaf. No text of
    /// the fault enters its details, which could hold anything: the program
    /// writes its note on standard error.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::internal_error();
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn internal_error() -> Self {
        Self::new(Reason::InternalError, &[])
    }
}

#[cfg(test)]
mod tests {
    use super::Code;
    use crate::ExitClass;

    /// Each code's description in the schema is its meaning.
    ///
    /// Scenario: the members of the schema derived from `Code`, beside `Code::ALL`.
    ///
    /// Expected behavior:
    /// - the members' descriptions are the codes' meanings, one for one and in
    ///   order.
    #[test]
    fn each_code_s_description_in_the_schema_is_its_meaning() {
        let schema = serde_json::to_value(schemars::schema_for!(Code)).unwrap();
        let described: Vec<&str> = schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|member| member["description"].as_str().unwrap())
            .collect();
        let meanings: Vec<&str> = Code::ALL.iter().map(|code| code.meaning()).collect();
        assert_eq!(described, meanings);
    }

    /// Each code sets its own exit class, and none sets success.
    ///
    /// Scenario: every code of `Code::ALL`, with the number of its exit class.
    ///
    /// Expected behavior:
    /// - the seven codes set the exit classes 1 to 7, in order;
    /// - no code sets the exit class `Success`.
    #[test]
    fn each_code_sets_its_own_exit_class_and_none_sets_success() {
        let numbers: Vec<u8> = Code::ALL
            .iter()
            .map(|code| code.exit_class().number())
            .collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6, 7]);
        assert!(
            Code::ALL
                .iter()
                .all(|code| code.exit_class() != ExitClass::Success)
        );
    }

    /// The seven codes are spelt in lower case with underscores, as their names.
    ///
    /// Scenario: `Code::ALL`, written as JSON as a list, and each code written alone.
    ///
    /// Expected behavior:
    /// - the list is written
    ///   `["generic","usage","not_found","refused","unauthenticated","invalid_input","transient"]`;
    /// - each code alone is written as the text of its name.
    #[test]
    fn the_seven_codes_are_spelt_in_lower_case_with_underscores_as_their_names() {
        let spelt = serde_json::to_string(&Code::ALL).unwrap();
        assert_eq!(
            spelt,
            r#"["generic","usage","not_found","refused","unauthenticated","invalid_input","transient"]"#
        );
        for code in Code::ALL {
            assert_eq!(serde_json::to_value(code).unwrap(), code.name());
        }
    }
}
