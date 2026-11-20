// SPDX-License-Identifier: Apache-2.0
//! What `doctor` reads from text: the version that a tool's version command
//! prints, a pin from a file of pins, with its line, and the portal's
//! `packageManager` against its pin of pnpm.

use super::{CHANNEL, LINT, PinFile, Pinned, Pins, TABLE, TOOLCHAIN_TABLE};
use crate::finding::Finding;
use crate::stages::site::pins::{self, ENGINES, PACKAGE_MANAGER};

/// Returns the first word of a version command's first line that reads as a
/// version, such as `1.100.0` in `rustc 1.100.0 (0ef1bc386 2026-11-09)`, and
/// `26.11.1` in Node's `v26.11.1`.
#[must_use]
pub fn version(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .next()?
        .split([' ', ','])
        .map(|word| {
            word.strip_prefix('v')
                .filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                .unwrap_or(word)
        })
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()) && word.contains('.'))
        .map(str::to_owned)
}

/// Returns the compiler's pin: `channel` under `[toolchain]` in the text of
/// `rust-toolchain.toml`.
#[must_use]
pub fn channel(text: &str) -> Option<String> {
    entry(text, TOOLCHAIN_TABLE, CHANNEL)
        .map(|(_, value)| value.trim().trim_matches('"').to_owned())
        .filter(|value| !value.is_empty())
}

/// The index and value of the line that sets `key` in `table`.
pub(crate) fn entry<'a>(text: &'a str, table: &str, key: &str) -> Option<(usize, &'a str)> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|line| line.trim() == table)?;
    lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .take_while(|(_, line)| !line.trim_start().starts_with('['))
        .find_map(|(index, line)| {
            let (name, value) = line.split_once('=')?;
            (name.trim().trim_matches('"') == key).then_some((index, value))
        })
}

/// The line that sets `key` in `table`, or the table itself when `key` is
/// `None` or not in it; 1 when the table is missing.
pub(crate) fn line_of(text: &str, table: &str, key: Option<&str>) -> u32 {
    let Some(start) = text.lines().position(|line| line.trim() == table) else {
        return 1;
    };
    let index = key
        .and_then(|key| entry(text, table, key))
        .map_or(start, |(index, _)| index);
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// The finding for a `packageManager` of `site/package.json` that is not
/// `pnpm@` and the version that `engines.pnpm` pins, so that the two never
/// name two versions.
pub(super) fn manager(site: &Pins) -> Option<Finding> {
    let pin = pins::engine(&site.text, Pinned::Pnpm.name())?;
    let wanted = format!("pnpm@{pin}");
    let named = pins::package_manager(&site.text);
    (named.as_deref() != Some(wanted.as_str())).then(|| {
        Finding::new(
            LINT,
            &site.path,
            pins::line(&site.text, PACKAGE_MANAGER, None),
            &format!(
                "`{PACKAGE_MANAGER}` is `{}`, and `{ENGINES}.pnpm` pins {pin}.",
                named.as_deref().unwrap_or("missing")
            ),
            &format!("Set `{PACKAGE_MANAGER}` to `{wanted}`, so that both name one version."),
        )
    })
}

/// The finding for a tool that has no pin in its file.
pub(super) fn unpinned(tool: Pinned, pins: &Pins) -> Finding {
    let name = tool.name();
    let (entry, table) = match tool.pin_file() {
        PinFile::Manifest => (format!("`{name} = \"<version>\"`"), TABLE),
        PinFile::Toolchain => (format!("`{CHANNEL} = \"<version>\"`"), TOOLCHAIN_TABLE),
        PinFile::Site => (format!("`\"{name}\": \"<version>\"`"), ENGINES),
    };
    Finding::new(
        LINT,
        &pins.path,
        tool.line(pins),
        &format!("The tool `{name}` has no pin."),
        &format!(
            "Add {entry} under `{table}` in `{}`, with the version that it reports in use.",
            pins.path
        ),
    )
}
