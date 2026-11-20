// SPDX-License-Identifier: Apache-2.0
//! What `doctor` reads from text: the version that a tool's version command
//! prints, and a pin from a file of pins, with its line.

use super::{CHANNEL, TOOLCHAIN_TABLE};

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
    use super::super::{TABLE, TOOLCHAIN_TABLE};
    use super::{channel, line_of, version};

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
