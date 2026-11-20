// SPDX-License-Identifier: Apache-2.0
//! The one exception to the licence policy that the release admits, held
//! here as well as in `packaging/release.toml`: MPL-2.0, for pathspec alone,
//! which hatchling needs to write the wheels, a tool of build time whose code
//! is in no artefact. The file's list of `[[build-licence-exception]]` must be
//! exactly [`EXCEPTION`]; a second exception, another package or another
//! licence is a finding, as it is a refusal of `package.py build-licences`.

use toml::de::{DeTable, DeValue};

use crate::finding::Finding;
use crate::release::{HOME, LINT};

/// The one exception, as package and licence.
pub const EXCEPTION: (&str, &str) = ("pathspec", "MPL-2.0");

/// The key of the exceptions in the home.
const KEY: &str = "build-licence-exception";

/// The finding of a list of exceptions in the home's TOML `text` other than
/// [`EXCEPTION`] alone.
#[must_use]
pub fn exceptions(text: &str) -> Vec<Finding> {
    let stated: Option<Vec<(String, String, usize)>> =
        DeTable::parse(text).ok().and_then(|document| {
            let Some(DeValue::Array(tables)) =
                document.get_ref().get(KEY).map(toml::Spanned::get_ref)
            else {
                return Some(Vec::new());
            };
            tables
                .iter()
                .map(|table| {
                    let DeValue::Table(table) = table.get_ref() else {
                        return None;
                    };
                    let field = |name: &str| {
                        table
                            .get(name)
                            .and_then(|value| value.get_ref().as_str())
                            .map(str::to_owned)
                    };
                    Some((field("package")?, field("licence")?, table.len()))
                })
                .collect()
        });
    let wanted = [(EXCEPTION.0.to_owned(), EXCEPTION.1.to_owned(), 2)];
    if stated.as_deref() == Some(&wanted[..]) {
        return Vec::new();
    }
    let line = text
        .lines()
        .position(|line| line.trim() == format!("[[{KEY}]]"))
        .map_or(1, |index| u32::try_from(index + 1).unwrap_or(u32::MAX));
    vec![Finding::new(
        LINT,
        HOME,
        line,
        &format!(
            "`{HOME}` states licence exceptions other than the one the release admits, `{}` under `{}` alone",
            EXCEPTION.0, EXCEPTION.1
        ),
        &format!(
            "State one `[[{KEY}]]`, with `package = \"{}\"` and `licence = \"{}\"` and nothing else; a wider exception is the project's decision, and it changes `tools/xtask/src/release/licence.rs` with it.",
            EXCEPTION.0, EXCEPTION.1
        ),
    )]
}

#[cfg(test)]
mod tests {
    use super::exceptions;

    const ONE: &str = "npm-scope = \"@x\"\n\n[[build-licence-exception]]\npackage = \"pathspec\"\nlicence = \"MPL-2.0\"\n";

    /// The one licence exception alone passes, and any other list of exceptions
    /// is found.
    ///
    /// Scenario: a home that states one build-licence exception, `pathspec`
    /// under MPL-2.0; then that home with a second exception, `tomlkit` under
    /// GPL-3.0-only; with the one exception naming `tomlkit`; with it under
    /// GPL-3.0-only; with a key `reached-through` added to it; and a home that
    /// states no exception.
    ///
    /// Expected behavior:
    /// - the one exception gives no finding;
    /// - a second exception gives one finding, at line 3, where the first
    ///   exception opens, which says that the list is other than the one;
    /// - the exception for another package gives one finding;
    /// - the exception under another licence gives one finding;
    /// - the exception with another key gives one finding;
    /// - a home with no exception gives one finding.
    #[test]
    fn the_one_exception_alone_passes_and_any_other_list_is_found() {
        assert_eq!(exceptions(ONE), Vec::new());
        let second = format!(
            "{ONE}\n[[build-licence-exception]]\npackage = \"tomlkit\"\nlicence = \"GPL-3.0-only\"\n"
        );
        assert_eq!(exceptions(&second).len(), 1);
        assert!(
            exceptions(&second)[0]
                .message
                .contains("other than the one")
        );
        assert_eq!(exceptions(&second)[0].line, 3);
        assert_eq!(exceptions(&ONE.replace("pathspec", "tomlkit")).len(), 1);
        assert_eq!(exceptions(&ONE.replace("MPL-2.0", "GPL-3.0-only")).len(), 1);
        assert_eq!(
            exceptions(&ONE.replace(
                "licence = \"MPL-2.0\"\n",
                "licence = \"MPL-2.0\"\nreached-through = \"*\"\n"
            ))
            .len(),
            1
        );
        assert_eq!(exceptions("npm-scope = \"@x\"\n").len(), 1);
    }
}
