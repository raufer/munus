// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask doctor`: every pinned tool against the version in use.
//!
//! The compiler's pin lives in `rust-toolchain.toml`, its one home, which
//! rustup also reads. The portal's Node and pnpm are pinned in `engines` of
//! `site/package.json`, their one home, which pnpm also reads. Every other pin
//! lives in `[package.metadata.pins]` of this crate's manifest. A tool whose
//! version differs from its pin is a finding of `PIN-001`, with the fix; a
//! tool that cannot say its version has failed. Each target that `targets` of
//! `rust-toolchain.toml` names is pinned there too, and one that the compiler
//! in use has not installed is a finding of `PIN-001` at that line.

mod pinned;

pub use pinned::{PinFile, Pinned};

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stages::dependencies::no_std;
use crate::stages::site::pins::{self, ENGINES, PACKAGE_MANAGER};
use crate::system::{RunError, System};

/// The id of every finding of `doctor`: the pins and the tools in use agree.
pub const LINT: &str = "PIN-001";

/// The file that pins the compiler, from the repository's root.
pub const TOOLCHAIN: &str = "rust-toolchain.toml";

/// The table of the manifest that holds the pins.
const TABLE: &str = "[package.metadata.pins]";

/// The table of the toolchain file that holds the compiler's pin.
pub(crate) const TOOLCHAIN_TABLE: &str = "[toolchain]";

/// The key of the toolchain file that holds the compiler's pin.
const CHANNEL: &str = "channel";

/// Holds one file of pins: its path from the root, and its text.
struct Pins {
    path: String,
    text: String,
}

/// Checks every pinned tool against the version in use.
#[must_use]
pub fn check(context: &Context, system: &dyn System) -> Outcome {
    // A file that cannot be read costs the findings only their line, and each
    // falls on line 1; cargo read the manifest to find the pins, and a
    // toolchain file that cannot be read holds no pin, which is a finding.
    let read = |path: String| Pins {
        text: system.read(&context.root.join(&path)).unwrap_or_default(),
        path,
    };
    let manifest = read(context.manifest());
    let toolchain = read(TOOLCHAIN.to_owned());
    let site = read(pins::MANIFEST.to_owned());
    let mut outcome = Outcome::default();
    for tool in Pinned::ALL {
        let (pins, pin) = match tool.pin_file() {
            PinFile::Manifest => (&manifest, context.pin(tool.name()).map(str::to_owned)),
            PinFile::Toolchain => (&toolchain, channel(&toolchain.text)),
            PinFile::Site => (&site, pins::engine(&site.text, tool.name())),
        };
        match pin {
            Some(pin) => outcome.absorb(compare(tool, &pin, context, system, pins)),
            None => outcome.findings.push(unpinned(tool, pins)),
        }
    }
    outcome.findings.extend(manager(&site));
    outcome.findings.extend(no_std::unnamed(&toolchain.text));
    for target in no_std::targets(&toolchain.text) {
        outcome.absorb(no_std::installed(&target, context, system, &toolchain.text));
    }
    for pin in &context.pins {
        let homed = |tool: &Pinned| tool.name() == pin.tool;
        if Pinned::ALL
            .iter()
            .any(|tool| homed(tool) && tool.pin_file() == PinFile::Manifest)
        {
            continue;
        }
        let fix = if Pinned::ALL.iter().any(homed) {
            format!("Remove the pin: the compiler's pin is `{CHANNEL}` in `{TOOLCHAIN}`.")
        } else {
            "Remove the pin, or add the tool to `Pinned` in `tools/xtask/src/doctor.rs`.".to_owned()
        };
        outcome.findings.push(Finding::new(
            LINT,
            &manifest.path,
            line_of(&manifest.text, TABLE, Some(&pin.tool)),
            &format!(
                "The pin `{}` names no tool that `doctor` reads from `{TABLE}`.",
                pin.tool
            ),
            &fix,
        ));
    }
    outcome.settle();
    outcome
}

/// The finding for a tool that has no pin in its file.
fn unpinned(tool: Pinned, pins: &Pins) -> Finding {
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

/// The finding for a `packageManager` of `site/package.json` that is not
/// `pnpm@` and the version that `engines.pnpm` pins, so that the two never
/// name two versions.
fn manager(site: &Pins) -> Option<Finding> {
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

fn compare(
    tool: Pinned,
    pin: &str,
    context: &Context,
    system: &dyn System,
    pins: &Pins,
) -> Outcome {
    let name = tool.name();
    let invocation = tool.asks(context, system, pin);
    let output = match system.run(&invocation) {
        Ok(output) => output,
        Err(RunError::NotFound) => {
            let message = format!(
                "The program `{}` was not found on `PATH`.",
                invocation.program
            );
            return Outcome::failed(ToolFailure::new(name, &message, &tool.install(pin)));
        }
        Err(RunError::Refused(why)) => {
            let message = format!(
                "The program `{}` could not start: {why}",
                invocation.program
            );
            return Outcome::failed(ToolFailure::new(name, &message, &tool.install(pin)));
        }
    };
    let Some(found) = output
        .succeeded()
        .then(|| version(&output.stdout))
        .flatten()
    else {
        let message = format!(
            "`{}` reported no version. It printed: {}",
            invocation.shown(),
            output.last_words()
        );
        return Outcome::failed(ToolFailure::new(name, &message, &tool.install(pin)));
    };
    let (message, fix) = match tool.holds(pin, &found) {
        Ok(true) => return Outcome::default(),
        Ok(false) => (
            format!(
                "`{}` reports {found}, and the pin is {pin}.",
                invocation.shown()
            ),
            format!("{} {}", tool.install(pin), tool.moved(&found)),
        ),
        Err(why) => (
            format!("The pin of `{name}` cannot be read: {why}."),
            "Write the pin as `>=X.Y.Z <N`, the form that `doctor` reads.".to_owned(),
        ),
    };
    Outcome::found(vec![Finding::new(
        LINT,
        &pins.path,
        tool.line(pins),
        &message,
        &fix,
    )])
}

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

#[cfg(test)]
mod tests {
    use super::{TABLE, TOOLCHAIN_TABLE, channel, line_of, version};

    const MANIFEST: &str = "[package]\nname = \"xtask\"\n\n[package.metadata.pins]\nast-grep = \"0.51.3\"\nuv = \"0.13.6\"\n\n[other]\nuv = \"9\"\n";

    const TOOLCHAIN: &str =
        "# a comment\n[toolchain]\nchannel = \"1.100.0\"\ncomponents = [\"clippy\"]\n";

    #[test]
    fn a_version_is_read_from_each_tool_s_first_line() {
        assert_eq!(
            version("rustc 1.100.0 (0ef1bc386 2026-11-09)\n"),
            Some("1.100.0".to_owned())
        );
        assert_eq!(
            version("cargo-nextest 0.9.152 (26ebeda79 2026-11-13)\nrelease: 0.9.152\n"),
            Some("0.9.152".to_owned())
        );
        assert_eq!(version("reuse, version 6.3.0\n"), Some("6.3.0".to_owned()));
        assert_eq!(
            version("uv 0.13.6 (329bf9448 2026-10-26 aarch64-apple-darwin)"),
            Some("0.13.6".to_owned())
        );
        assert_eq!(version("ast-grep 0.51.3\n"), Some("0.51.3".to_owned()));
        assert_eq!(version("cargo-deny 0.21.0\n"), Some("0.21.0".to_owned()));
        assert_eq!(version("Version: 1.14.0\n\n"), Some("1.14.0".to_owned()));
        assert_eq!(version("v26.11.1\n"), Some("26.11.1".to_owned()));
        assert_eq!(version("10.15.1\n"), Some("10.15.1".to_owned()));
        assert_eq!(version("no version here"), None);
    }

    #[test]
    fn a_pin_is_found_on_its_own_line_inside_the_table() {
        assert_eq!(line_of(MANIFEST, TABLE, Some("uv")), 6);
        assert_eq!(line_of(MANIFEST, TABLE, Some("reuse")), 4);
        assert_eq!(line_of(MANIFEST, TABLE, None), 4);
        assert_eq!(line_of("[package]\n", TABLE, Some("uv")), 1);
    }

    #[test]
    fn the_compiler_s_pin_is_the_toolchain_file_s_channel() {
        assert_eq!(channel(TOOLCHAIN), Some("1.100.0".to_owned()));
        assert_eq!(line_of(TOOLCHAIN, TOOLCHAIN_TABLE, Some("channel")), 3);
        assert_eq!(channel("[toolchain]\ncomponents = []\n"), None);
        assert_eq!(channel("channel = \"1.100.0\"\n"), None);
        assert_eq!(channel(""), None);
    }
}
