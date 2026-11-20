// SPDX-License-Identifier: Apache-2.0
//! Each tool that `doctor` checks: its name as its pin spells it, the file
//! that holds its pin, the command that prints the version in use, and how to
//! install it or move its pin.

use super::{CHANNEL, Pins, TABLE, TOOLCHAIN, TOOLCHAIN_TABLE, line_of};
use crate::context::Context;
use crate::stages::reuse;
use crate::stages::site::pins::{self, ENGINES, PACKAGE_MANAGER};
use crate::system::{Invocation, System};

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
    /// The linter of the workflows, run by the workflow's job `verify`.
    Zizmor,
    /// The secret scanner, run by the workflow's job `verify` over a change's
    /// commits.
    Betterleaks,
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
    /// Every tool that `doctor` checks.
    pub const ALL: [Self; 12] = [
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
        Self::Zizmor,
        Self::Betterleaks,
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
            Self::Zizmor => "zizmor",
            Self::Betterleaks => "betterleaks",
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
            | Self::Zizmor
            | Self::Betterleaks => PinFile::Manifest,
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
            | Self::Zizmor
            | Self::Betterleaks => Ok(found == pin),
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
            Self::Zizmor => Invocation::new("zizmor", &["--version"], root),
            Self::Betterleaks => Invocation::new("betterleaks", &["version"], root),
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
            Self::AstGrep | Self::Deny | Self::Shear | Self::Jscpd => format!(
                "Install it with `cargo install --locked {} --version {version}`.",
                self.name()
            ),
            Self::Node => format!("Install a Node that `{version}` admits, and put it on `PATH`."),
            Self::Pnpm => format!("Install pnpm {version}, and put it on `PATH`."),
            Self::Zizmor => format!(
                "Install it with `uv tool install zizmor=={version}`, or as `.github/workflows/ci.yml` does."
            ),
            Self::Betterleaks => format!(
                "Install betterleaks {version} from its release, as `.github/workflows/ci.yml` does, and put it on `PATH`."
            ),
        }
    }

    /// Returns how to move the pin instead, as an instruction.
    pub(super) fn moved(self, found: &str) -> String {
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
            | Self::Zizmor
            | Self::Betterleaks => {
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
    pub(super) fn line(self, pins: &Pins) -> u32 {
        let name = self.name();
        match self.pin_file() {
            PinFile::Manifest => line_of(&pins.text, TABLE, Some(name)),
            PinFile::Toolchain => line_of(&pins.text, TOOLCHAIN_TABLE, Some(CHANNEL)),
            PinFile::Site => pins::line(&pins.text, name, Some(ENGINES)),
        }
    }
}
