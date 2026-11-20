// SPDX-License-Identifier: Apache-2.0
//! The program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::main(
        std::env::args_os().skip(1),
        |name| std::env::var_os(name),
        &cli::SystemClock,
    )
}
