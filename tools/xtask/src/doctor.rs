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
//!
//! A tool that only the release runs, such as `cargo-cyclonedx`, is pinned in
//! the same table and checked where the release runs: `doctor --release`
//! checks those tools alone, and `doctor` all the others.

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stages::dependencies::no_std;
use crate::stages::reuse;
use crate::stages::site::pins::{self, ENGINES, PACKAGE_MANAGER};
use crate::system::{Invocation, RunError, System};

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

/// Names each tool that `doctor` checks against its pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pinned {
    /// The Rust compiler, which fixes cargo, rustfmt, Clippy and rustdoc.
    Rustc,
    /// The test runner.
    Nextest,
    /// The Python project manager that runs the models' tests and `uvx`.
    Uv,
    /// The licence checker, run through `uvx`.
    Reuse,
    /// The structural linter, which runs the rules of `xtask/src/rules/ast-grep`.
    AstGrep,
    /// The dependency policy's checker, which reads `deny.toml`.
    Deny,
    /// The finder of a dependency that nothing uses.
    Shear,
    /// The finder of code written twice.
    Jscpd,
    /// The runtime of the portal's build.
    Node,
    /// The package manager that installs and builds the portal.
    Pnpm,
    /// The writer of each artefact's bill of materials, which the release
    /// alone runs.
    Cyclonedx,
}

/// Names the tools that one run of `doctor` checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tools {
    /// Every tool that `verify` runs: `doctor`.
    Verify,
    /// Every tool that the release alone runs: `doctor --release`.
    Release,
}

/// Names the file that holds a tool's pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinFile {
    /// `[package.metadata.pins]` of this crate's manifest.
    Manifest,
    /// `channel` of `rust-toolchain.toml`.
    Toolchain,
    /// `engines` of `site/package.json`.
    Site,
}

impl Pinned {
    /// Every tool that the release alone runs, which `doctor --release`
    /// checks.
    pub const RELEASE: [Self; 1] = [Self::Cyclonedx];

    /// Every tool that `verify` runs, which `doctor` checks.
    pub const ALL: [Self; 10] = [
        Self::Rustc,
        Self::Nextest,
        Self::Uv,
        Self::Reuse,
        Self::AstGrep,
        Self::Deny,
        Self::Shear,
        Self::Jscpd,
        Self::Node,
        Self::Pnpm,
    ];

    /// Returns the tool's name, as its pin spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rustc => "rustc",
            Self::Nextest => "cargo-nextest",
            Self::Uv => "uv",
            Self::Reuse => "reuse",
            Self::AstGrep => "ast-grep",
            Self::Deny => "cargo-deny",
            Self::Shear => "cargo-shear",
            Self::Jscpd => "jscpd",
            Self::Node => "node",
            Self::Pnpm => "pnpm",
            Self::Cyclonedx => "cargo-cyclonedx",
        }
    }

    /// Returns the file that holds the tool's pin.
    #[must_use]
    pub const fn pin_file(self) -> PinFile {
        match self {
            Self::Rustc => PinFile::Toolchain,
            Self::Nextest
            | Self::Uv
            | Self::Reuse
            | Self::AstGrep
            | Self::Deny
            | Self::Shear
            | Self::Jscpd
            | Self::Cyclonedx => PinFile::Manifest,
            Self::Node | Self::Pnpm => PinFile::Site,
        }
    }

    /// Returns whether the version in use, `found`, is what `pin` pins:
    /// Node's pin is a range, and every other pin one version.
    ///
    /// # Errors
    ///
    /// Returns why, when the pin is a range that `doctor` cannot read.
    pub fn holds(self, pin: &str, found: &str) -> Result<bool, String> {
        match self {
            Self::Node => pins::admits(pin, found),
            Self::Rustc
            | Self::Nextest
            | Self::Uv
            | Self::Reuse
            | Self::AstGrep
            | Self::Deny
            | Self::Shear
            | Self::Jscpd
            | Self::Pnpm
            | Self::Cyclonedx => Ok(found == pin),
        }
    }

    /// Returns the command that prints the version in use.
    #[must_use]
    pub fn asks(self, context: &Context, system: &dyn System, pin: &str) -> Invocation {
        let root = &context.root;
        match self {
            Self::Rustc => {
                let rustc = system.var("RUSTC").unwrap_or_else(|| "rustc".to_owned());
                Invocation::new(&rustc, &["--version"], root)
            }
            Self::Nextest => Invocation::new(&context.cargo, &["nextest", "--version"], root),
            Self::Uv => Invocation::new("uv", &["--version"], root),
            Self::Reuse => Invocation::new(
                "uvx",
                &["--from", &reuse::package(pin), "reuse", "--version"],
                root,
            ),
            Self::AstGrep => Invocation::new("ast-grep", &["--version"], root),
            Self::Deny => Invocation::new(&context.cargo, &["deny", "--version"], root),
            Self::Shear => Invocation::new(&context.cargo, &["shear", "--version"], root),
            Self::Jscpd => Invocation::new("jscpd", &["--version"], root),
            Self::Node => Invocation::new("node", &["--version"], root),
            Self::Pnpm => Invocation::new("pnpm", &["--version"], root),
            Self::Cyclonedx => Invocation::new(&context.cargo, &["cyclonedx", "--version"], root),
        }
    }

    /// Returns how to install the tool at `version`, as an instruction.
    #[must_use]
    pub fn install(self, version: &str) -> String {
        match self {
            Self::Rustc => format!(
                "Run without a toolchain override, such as `cargo +<toolchain>`, `RUSTUP_TOOLCHAIN` or `rustup override`, so that rustup runs the toolchain that `{TOOLCHAIN}` names; install it with `rustup toolchain install {version}` if it is missing."
            ),
            Self::Nextest => format!(
                "Install it with `cargo install --locked cargo-nextest --version {version}`."
            ),
            Self::Uv => format!("Install `uv` {version}, and put it on `PATH`."),
            Self::Reuse => format!(
                "Run `uvx --from '{}' reuse --version` alone to read why it does not start.",
                reuse::package(version)
            ),
            Self::AstGrep | Self::Deny | Self::Shear | Self::Jscpd | Self::Cyclonedx => format!(
                "Install it with `cargo install --locked {} --version {version}`.",
                self.name()
            ),
            Self::Node => format!("Install a Node that `{version}` admits, and put it on `PATH`."),
            Self::Pnpm => format!("Install pnpm {version}, and put it on `PATH`."),
        }
    }

    /// Returns how to move the pin instead, as an instruction.
    fn moved(self, found: &str) -> String {
        match self {
            Self::Rustc => format!(
                "Or set `{CHANNEL}` in `{TOOLCHAIN}` to {found} in the change that moves the toolchain to it."
            ),
            Self::Nextest
            | Self::Uv
            | Self::Reuse
            | Self::AstGrep
            | Self::Deny
            | Self::Shear
            | Self::Jscpd
            | Self::Cyclonedx => {
                format!("Or set the pin to {found} in the change that moves the tool to it.")
            }
            Self::Node => format!(
                "Or set `{ENGINES}.node` in `{}` to a range that admits {found} in the change that moves the tool to it.",
                pins::MANIFEST
            ),
            Self::Pnpm => format!(
                "Or set `{ENGINES}.pnpm` and `{PACKAGE_MANAGER}` to {found} in the change that moves the tool to it."
            ),
        }
    }

    /// Returns the line of `pins` that sets this tool's pin, or the line of
    /// its table when the pin is not there.
    fn line(self, pins: &Pins) -> u32 {
        let name = self.name();
        match self.pin_file() {
            PinFile::Manifest => line_of(&pins.text, TABLE, Some(name)),
            PinFile::Toolchain => line_of(&pins.text, TOOLCHAIN_TABLE, Some(CHANNEL)),
            PinFile::Site => pins::line(&pins.text, name, Some(ENGINES)),
        }
    }
}

/// Holds one file of pins: its path from the root, and its text.
struct Pins {
    path: String,
    text: String,
}

/// Checks each pinned tool of `tools` against the version in use.
#[must_use]
pub fn check(context: &Context, system: &dyn System, tools: Tools) -> Outcome {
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
    let checked: &[Pinned] = match tools {
        Tools::Verify => &Pinned::ALL,
        Tools::Release => &Pinned::RELEASE,
    };
    for &tool in checked {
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
    if tools == Tools::Verify {
        outcome.findings.extend(manager(&site));
        outcome.findings.extend(no_std::unnamed(&toolchain.text));
        for target in no_std::targets(&toolchain.text) {
            outcome.absorb(no_std::installed(&target, context, system, &toolchain.text));
        }
    }
    let every = || Pinned::ALL.iter().chain(Pinned::RELEASE.iter());
    for pin in &context.pins {
        let homed = |tool: &Pinned| tool.name() == pin.tool;
        if every().any(|tool| homed(tool) && tool.pin_file() == PinFile::Manifest) {
            continue;
        }
        let fix = if every().any(homed) {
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
