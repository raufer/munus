// SPDX-License-Identifier: Apache-2.0
//! Which form an output takes, and whether its rendering has colour, from the
//! line and the process's variables.
//!
//! The output is the one line of JSON unless a person asks for the readable
//! form: with `--human` on the line, or with the variable `MUNUS_OUTPUT`. The
//! flag wins over the variable. A value of the variable that is not
//! understood is never read as the default: a line that the parser reads is
//! refused for it as `invalid_setting`, `--human` or not, and a line that the
//! parser refuses is refused for the line first. An empty value is no value. Colour is off when
//! `NO_COLOR` is set to any text that is not empty, and on a stream that is
//! not a terminal.

use std::ffi::OsString;

/// The variable that asks for a form, as `--human` does.
pub const OUTPUT: &str = "MUNUS_OUTPUT";

/// The variable that turns colour off, whatever the stream.
pub const NO_COLOR: &str = "NO_COLOR";

/// The form of an output: what a reader is given.
///
/// # Examples
///
/// ```
/// use munus_cli::{Form, Settings};
///
/// let settings = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "human".into()));
/// assert_eq!(settings.form(), Ok(Some(Form::Human)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The output as one line of JSON: what every program reads.
    Json,
    /// The rendering for a person, made from the output alone.
    Human,
}

impl Form {
    /// Every form, by the value of `MUNUS_OUTPUT` that asks for it.
    const VALUES: [(&'static str, Self); 2] = [("json", Self::Json), ("human", Self::Human)];

    /// Returns the values of `MUNUS_OUTPUT` that are understood, as a refusal states them.
    pub(crate) fn expected() -> String {
        let values: Vec<String> = Self::VALUES
            .iter()
            .map(|(value, _)| format!("`{value}`"))
            .collect();
        values.join(" or ")
    }
}

/// Whether a rendering is painted for a terminal: colour only adds to what its words say.
///
/// # Examples
///
/// ```
/// let settings = munus_cli::Settings::read(|name| (name == "NO_COLOR").then(|| "1".into()));
/// assert_eq!(settings.colour(munus_cli::Stream::Terminal), munus_cli::Colour::Off);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// The rendering carries colour.
    On,
    /// The rendering is plain text.
    Off,
}

/// What a stream is attached to.
///
/// # Examples
///
/// ```
/// let settings = munus_cli::Settings::read(|_| None);
/// assert_eq!(settings.colour(munus_cli::Stream::Other), munus_cli::Colour::Off);
/// assert_eq!(settings.colour(munus_cli::Stream::Terminal), munus_cli::Colour::On);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// A terminal, where a person reads.
    Terminal,
    /// A file, a pipe, or anything else.
    Other,
}

/// What the process's variables say of the output: `MUNUS_OUTPUT` and `NO_COLOR`, as they were set.
///
/// # Examples
///
/// ```
/// let settings = munus_cli::Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "loud".into()));
/// assert_eq!(settings.form(), Err("loud".to_owned()));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    output: Option<String>,
    no_color: Option<String>,
}

impl Settings {
    /// Returns the settings that `variable` gives, which returns a variable's value by its name.
    ///
    /// A value that is not UTF-8 is read with each byte it cannot spell
    /// replaced, so it is refused as a value that is not understood.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_cli::Settings::read(|_| None), munus_cli::Settings::default());
    /// ```
    pub fn read(variable: impl Fn(&str) -> Option<OsString>) -> Self {
        let text =
            |name| variable(name).map(|value: OsString| value.to_string_lossy().into_owned());
        Self {
            output: text(OUTPUT),
            no_color: text(NO_COLOR),
        }
    }

    /// Returns the form that `MUNUS_OUTPUT` asks for: none when it is unset or empty.
    ///
    /// # Errors
    ///
    /// The value as it was set, when it is neither `json` nor `human`.
    ///
    /// # Examples
    ///
    /// ```
    /// let settings = munus_cli::Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "json".into()));
    /// assert_eq!(settings.form(), Ok(Some(munus_cli::Form::Json)));
    /// ```
    pub fn form(&self) -> Result<Option<Form>, String> {
        match self.output.as_deref() {
            None | Some("") => Ok(None),
            Some(value) => Form::VALUES
                .iter()
                .find(|(name, _)| *name == value)
                .map(|(_, form)| Some(*form))
                .ok_or_else(|| value.to_owned()),
        }
    }

    /// Returns whether a rendering written to `stream` carries colour.
    ///
    /// # Examples
    ///
    /// ```
    /// let settings = munus_cli::Settings::read(|name| (name == "NO_COLOR").then(|| "".into()));
    /// assert_eq!(settings.colour(munus_cli::Stream::Terminal), munus_cli::Colour::On);
    /// ```
    #[must_use]
    pub fn colour(&self, stream: Stream) -> Colour {
        let no_color = self
            .no_color
            .as_deref()
            .is_some_and(|value| !value.is_empty());
        match stream {
            Stream::Terminal if !no_color => Colour::On,
            Stream::Terminal | Stream::Other => Colour::Off,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Colour, Form, Settings, Stream};

    /// Returns the settings of a process whose only variables are `set`.
    fn settings(set: &[(&str, &str)]) -> Settings {
        let set: Vec<(String, String)> = set
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        Settings::read(|name| {
            set.iter()
                .find(|(given, _)| given == name)
                .map(|(_, value)| value.into())
        })
    }

    /// `MUNUS_OUTPUT` asks for either form, and any other value is not understood.
    ///
    /// Scenario: a process with no variable set, and processes whose one variable is
    /// `MUNUS_OUTPUT`, set in turn to the empty text, `json`, `human`, `Human` and `1`.
    ///
    /// Expected behavior:
    /// - unset and empty, the variable asks for no form;
    /// - `json` asks for JSON;
    /// - `human` asks for the readable form;
    /// - `Human` is not understood, and given back as it was set;
    /// - `1` is not understood, and given back as it was set.
    #[test]
    fn the_variable_asks_for_either_form_and_refuses_any_other_value() {
        assert_eq!(settings(&[]).form(), Ok(None));
        assert_eq!(settings(&[("MUNUS_OUTPUT", "")]).form(), Ok(None));
        assert_eq!(
            settings(&[("MUNUS_OUTPUT", "json")]).form(),
            Ok(Some(Form::Json))
        );
        assert_eq!(
            settings(&[("MUNUS_OUTPUT", "human")]).form(),
            Ok(Some(Form::Human))
        );
        assert_eq!(
            settings(&[("MUNUS_OUTPUT", "Human")]).form(),
            Err("Human".to_owned())
        );
        assert_eq!(
            settings(&[("MUNUS_OUTPUT", "1")]).form(),
            Err("1".to_owned())
        );
    }

    /// A rendering has colour on a terminal, unless `NO_COLOR` is set to a text that is not
    /// empty.
    ///
    /// Scenario: a process with no variable set, writing to a terminal and to another
    /// stream; and a process whose one variable is `NO_COLOR`, set to `1` and to the empty
    /// text, writing to a terminal.
    ///
    /// Expected behavior:
    /// - with no variable, colour is on for a terminal;
    /// - with no variable, colour is off for another stream;
    /// - with `NO_COLOR` set to `1`, colour is off for a terminal;
    /// - with `NO_COLOR` empty, colour is on for a terminal.
    #[test]
    fn colour_needs_a_terminal_and_no_no_color() {
        assert_eq!(settings(&[]).colour(Stream::Terminal), Colour::On);
        assert_eq!(settings(&[]).colour(Stream::Other), Colour::Off);
        assert_eq!(
            settings(&[("NO_COLOR", "1")]).colour(Stream::Terminal),
            Colour::Off
        );
        assert_eq!(
            settings(&[("NO_COLOR", "")]).colour(Stream::Terminal),
            Colour::On
        );
    }

    /// The refusal of `MUNUS_OUTPUT` names every value that is understood.
    ///
    /// Scenario: the forms, each with the value of `MUNUS_OUTPUT` that asks for it.
    ///
    /// Expected behavior:
    /// - the values understood, as a refusal states them, are `` `json` or `human` ``,
    ///   asserted whole.
    #[test]
    fn the_refusal_names_every_value_understood() {
        assert_eq!(Form::expected(), "`json` or `human`");
    }
}
