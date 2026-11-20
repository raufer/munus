// SPDX-License-Identifier: Apache-2.0
//! The exit classes: the number a command exits with, one of eight.

/// One of the eight classes a command exits with, each with its number and its meaning.
///
/// The sum is closed for good: a ninth class would change what every script
/// that reads a command's exit status sees. A success has class `0`; a
/// refusal has the class its [`Code`](crate::Code) sets.
///
/// # Examples
///
/// ```
/// use munus_wire::ExitClass;
///
/// assert_eq!(ExitClass::Refused.number(), 4);
/// assert_eq!(ExitClass::Refused.meaning(), "refused by state or rule");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExitClass {
    /// `0`: the command did what was asked.
    Success,
    /// `1`: a refusal that no other class describes.
    Generic,
    /// `2`: the command was called in a form it does not take.
    Usage,
    /// `3`: what the command was asked about does not exist.
    NotFound,
    /// `4`: the plane's state or one of its rules refused the act.
    Refused,
    /// `5`: the caller is not authenticated.
    Unauthenticated,
    /// `6`: the input does not have the shape the command takes.
    InvalidInput,
    /// `7`: the command could not finish, and the same call may succeed later.
    Transient,
}

impl ExitClass {
    /// Returns the number the command exits with.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ExitClass::Success.number(), 0);
    /// assert_eq!(munus_wire::ExitClass::Transient.number(), 7);
    /// ```
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Generic => 1,
            Self::Usage => 2,
            Self::NotFound => 3,
            Self::Refused => 4,
            Self::Unauthenticated => 5,
            Self::InvalidInput => 6,
            Self::Transient => 7,
        }
    }

    /// Returns what the class means, in the words of the contract for the command line.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ExitClass::NotFound.meaning(), "not found");
    /// ```
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Generic => "generic",
            Self::Usage => "usage",
            Self::NotFound => "not found",
            Self::Refused => "refused by state or rule",
            Self::Unauthenticated => "unauthenticated",
            Self::InvalidInput => "invalid input",
            Self::Transient => "transient",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExitClass;

    const EVERY: [ExitClass; 8] = [
        ExitClass::Success,
        ExitClass::Generic,
        ExitClass::Usage,
        ExitClass::NotFound,
        ExitClass::Refused,
        ExitClass::Unauthenticated,
        ExitClass::InvalidInput,
        ExitClass::Transient,
    ];

    /// The eight exit classes are numbered from zero to seven, each with the meaning
    /// the contract gives it.
    ///
    /// Scenario: every member of `ExitClass`, in the order of its number, each with
    /// its number and its meaning.
    ///
    /// Expected behavior:
    /// - the classes read, in order, 0 `success`, 1 `generic`, 2 `usage`,
    ///   3 `not found`, 4 `refused by state or rule`, 5 `unauthenticated`,
    ///   6 `invalid input` and 7 `transient`.
    #[test]
    fn the_eight_classes_are_numbered_zero_to_seven_with_the_contract_s_meanings() {
        let table: Vec<(u8, &str)> = EVERY
            .iter()
            .map(|class| (class.number(), class.meaning()))
            .collect();
        assert_eq!(
            table,
            [
                (0, "success"),
                (1, "generic"),
                (2, "usage"),
                (3, "not found"),
                (4, "refused by state or rule"),
                (5, "unauthenticated"),
                (6, "invalid input"),
                (7, "transient"),
            ]
        );
    }
}
