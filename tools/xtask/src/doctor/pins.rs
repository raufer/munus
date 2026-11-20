// SPDX-License-Identifier: Apache-2.0
//! The portal's toolchain pins, in `site/package.json`, their one home, which
//! pnpm enforces and `cargo xtask doctor` checks: `engines.node`, a range of
//! the form `>=X.Y.Z <N`; `engines.pnpm`, one version; and `packageManager`,
//! `pnpm@` and that same version.

use serde_json::Value;

/// The member's manifest, which holds the pins, from the root.
pub const MANIFEST: &str = "site/package.json";

/// The table of the manifest that holds the pins.
pub const ENGINES: &str = "engines";

/// The key of the manifest that names the package manager.
pub const PACKAGE_MANAGER: &str = "packageManager";

/// Returns the pin of `tool` under `engines` in the manifest's text.
#[must_use]
pub fn engine(text: &str, tool: &str) -> Option<String> {
    let manifest: Value = serde_json::from_str(text).ok()?;
    manifest
        .get(ENGINES)?
        .get(tool)?
        .as_str()
        .map(str::to_owned)
}

/// Returns the manifest's `packageManager`.
#[must_use]
pub fn package_manager(text: &str) -> Option<String> {
    let manifest: Value = serde_json::from_str(text).ok()?;
    manifest.get(PACKAGE_MANAGER)?.as_str().map(str::to_owned)
}

/// Returns whether `version` lies in `range`, which must be of the form
/// `>=X.Y.Z <N`: at least `X.Y.Z`, and below `N.0.0`.
///
/// # Errors
///
/// Returns why, when `range` or `version` is not of the form read.
pub fn admits(range: &str, version: &str) -> Result<bool, String> {
    let form = || format!("`{range}` is not of the form `>=X.Y.Z <N`");
    let (lower, upper) = range
        .strip_prefix(">=")
        .and_then(|rest| rest.split_once(" <"))
        .ok_or_else(form)?;
    let lower = triple(lower).ok_or_else(form)?;
    let upper: u64 = upper.parse().map_err(|_| form())?;
    let version = triple(version).ok_or_else(|| format!("`{version}` is no version"))?;
    Ok(lower <= version && version < (upper, 0, 0))
}

/// `X.Y.Z` as three numbers.
fn triple(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.').map(str::parse::<u64>);
    let triple = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    parts.next().is_none().then_some(triple)
}

/// Returns the line of the manifest's text that sets `key`, inside the
/// object `within` when it is given: the line of `within` when the key is
/// not in it, and 1 when neither is there.
#[must_use]
pub fn line(text: &str, key: &str, within: Option<&str>) -> u32 {
    let lines: Vec<&str> = text.lines().collect();
    let sets = |line: &&str, name: &str| line.trim_start().starts_with(&format!("\"{name}\":"));
    let start = match within {
        Some(object) => {
            let Some(start) = lines.iter().position(|line| sets(line, object)) else {
                return 1;
            };
            start
        }
        None => 0,
    };
    let found = lines
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, line)| sets(line, key))
        .map_or(start, |(index, _)| index);
    u32::try_from(found + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{ENGINES, admits, engine, line, package_manager};

    /// The head of the tree's `site/package.json`.
    const MANIFEST: &str = "{\n  \"name\": \"munus-site\",\n  \"private\": true,\n  \"version\": \"0.0.0\",\n  \"description\": \"The portal.\",\n  \"packageManager\": \"pnpm@10.15.1\",\n  \"engines\": {\n    \"node\": \">=26.0.0 <27\",\n    \"pnpm\": \"10.15.1\"\n  }\n}\n";

    /// The site's pins of Node and pnpm are read from its manifest, each with
    /// its line.
    ///
    /// Scenario: the head of the site's `package.json`, whose `packageManager`,
    /// at line 6, is `pnpm@10.15.1`, and whose `engines`, at line 7, states
    /// `node` as `>=26.0.0 <27` at line 8 and `pnpm` as 10.15.1 at line 9; an
    /// empty object; and text that is not JSON.
    ///
    /// Expected behavior:
    /// - `node` is `>=26.0.0 <27`, `pnpm` is 10.15.1, and the package manager
    ///   is `pnpm@10.15.1`;
    /// - `node` is at line 8, `pnpm` at line 9, and `packageManager` at line 6;
    /// - `deno`, which `engines` does not state, is at the line of `engines`,
    ///   7;
    /// - in the empty object, `node` is at line 1;
    /// - the text that is not JSON gives no `node`.
    #[test]
    fn the_pins_are_read_with_their_lines() {
        assert_eq!(engine(MANIFEST, "node").as_deref(), Some(">=26.0.0 <27"));
        assert_eq!(engine(MANIFEST, "pnpm").as_deref(), Some("10.15.1"));
        assert_eq!(package_manager(MANIFEST).as_deref(), Some("pnpm@10.15.1"));
        assert_eq!(line(MANIFEST, "node", Some(ENGINES)), 8);
        assert_eq!(line(MANIFEST, "pnpm", Some(ENGINES)), 9);
        assert_eq!(line(MANIFEST, "packageManager", None), 6);
        assert_eq!(line(MANIFEST, "deno", Some(ENGINES)), 7);
        assert_eq!(line("{}", "node", Some(ENGINES)), 1);
        assert_eq!(engine("not json", "node"), None);
    }

    /// A range of the form `>=X.Y.Z <N` admits a version from its floor to
    /// below its ceiling.
    ///
    /// Scenario: the range `>=26.0.0 <27` against 26.0.0, 26.11.1 and 27.0.0;
    /// the range `>=26.2.0 <27` against 26.1.9; a range written `^26.0.0`; and
    /// the version 26.11, which lacks a part.
    ///
    /// Expected behavior:
    /// - 26.0.0 and 26.11.1 are admitted;
    /// - 27.0.0, and 26.1.9 under the floor of 26.2.0, are not;
    /// - `^26.0.0` is refused, with
    ///   `` `^26.0.0` is not of the form `>=X.Y.Z <N` ``;
    /// - 26.11 is refused, with `` `26.11` is no version ``.
    #[test]
    fn a_range_admits_from_its_floor_to_below_its_ceiling() {
        assert_eq!(admits(">=26.0.0 <27", "26.0.0"), Ok(true));
        assert_eq!(admits(">=26.0.0 <27", "26.11.1"), Ok(true));
        assert_eq!(admits(">=26.0.0 <27", "27.0.0"), Ok(false));
        assert_eq!(admits(">=26.2.0 <27", "26.1.9"), Ok(false));
        assert_eq!(
            admits("^26.0.0", "26.11.1"),
            Err("`^26.0.0` is not of the form `>=X.Y.Z <N`".to_owned())
        );
        assert_eq!(
            admits(">=26.0.0 <27", "26.11"),
            Err("`26.11` is no version".to_owned())
        );
    }
}
