// SPDX-License-Identifier: Apache-2.0
//! What holds the kernel: its build for a target with no `std` (the stage
//! `wasm32v1-none`), a rest pattern over fields that can be named
//! (`clippy::rest_pattern_accessible_field`, denied in the kernel) and a
//! position read by a catch-all (`SUM-001`), each with a case that must fail;
//! and `doctor` on the target that `rust-toolchain.toml` names. Each case
//! under `cases/kernel/` was recorded on a scratch git repository, a copy of
//! the tree with one planted fault or its control, run through `cargo xtask
//! verify --fast`; it is read and replayed as the known findings' cases are.

use xtask::finding::Exit;
use xtask::stages::dependencies::no_std::TARGET;

use crate::fake::{Fake, TOOLCHAIN, exits, run};
use crate::known::{NONE, replayed};

/// The kernel's own source, which denies the lint on rest patterns.
const KERNEL: &str = include_str!("../../../../crates/contexts/plane/domain/kernel/src/lib.rs");
/// The toolchain file, which names the target.
const TOOLCHAIN_FILE: &str = include_str!("../../../../rust-toolchain.toml");

#[test]
fn a_use_of_std_in_the_kernel_fails_its_build_for_the_target_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/kernel/no-std-std.txt")),
        ["[E0463] crates/contexts/plane/domain/kernel/src/lib.rs:19"]
    );
}

#[test]
fn a_dependency_added_to_the_kernel_is_map_004_and_one_that_needs_std_fails_its_build() {
    assert_eq!(
        replayed(include_str!("cases/kernel/no-std-dependency.txt")),
        [
            "[E0463] crates/contexts/plane/domain/kernel/Cargo.toml:1",
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:21",
        ]
    );
}

#[test]
fn a_change_to_the_kernel_that_builds_with_no_std_passes() {
    assert_eq!(
        replayed(include_str!("cases/kernel/no-std-control.txt")),
        NONE
    );
}

#[test]
fn a_rest_pattern_over_fields_that_can_be_named_is_refused_in_the_kernel() {
    assert_eq!(
        replayed(include_str!("cases/kernel/rest-pattern.txt")),
        [
            "[clippy::rest_pattern_accessible_field] crates/contexts/plane/domain/kernel/src/shape/task.rs:172"
        ]
    );
    assert!(KERNEL.contains("#![deny(clippy::rest_pattern_accessible_field)]"));
}

#[test]
fn a_position_read_by_matches_or_by_if_let_else_is_sum_001() {
    assert_eq!(
        replayed(include_str!("cases/kernel/sum-001.txt")),
        [
            "[SUM-001] crates/contexts/plane/domain/kernel/src/shape/task.rs:172",
            "[SUM-001] crates/contexts/plane/domain/kernel/src/shape/task.rs:178",
        ]
    );
}

#[test]
fn a_toolchain_file_that_stops_naming_the_target_is_pin_001_at_its_table_and_one_that_names_it_passes()
 {
    assert_eq!(
        replayed(include_str!("cases/kernel/toolchain-unnamed.txt")),
        ["[PIN-001] rust-toolchain.toml:7"]
    );
    assert_eq!(
        replayed(include_str!("cases/kernel/toolchain-control.txt")),
        NONE
    );
}

#[test]
fn doctor_finds_a_toolchain_file_that_does_not_name_the_target() {
    let fake = Fake::clean().with_file(TOOLCHAIN, "[toolchain]\nchannel = \"1.100.0\"\n");

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] rust-toolchain.toml:1: `targets` of `rust-toolchain.toml` does not name `wasm32v1-none`, which the stage `wasm32v1-none` builds `munus-kernel` for, so rustup does not install it with the toolchain. — fix: Add `targets = [\"wasm32v1-none\"]` under `[toolchain]` in `rust-toolchain.toml`, or add `\"wasm32v1-none\"` to the list that `targets` holds."
        ]
    );
    assert!(!fake.ran("--print target-libdir"));
}

#[test]
fn the_toolchain_file_names_the_target_that_the_kernel_builds_for() {
    let targets = xtask::stages::dependencies::no_std::targets(TOOLCHAIN_FILE);

    assert_eq!(targets, [TARGET]);
}

/// A toolchain file that names the target, and a folder of its crates other
/// than the fake's own, which holds nothing until a test puts a file there.
const NAMED: &str = "[toolchain]\nchannel = \"1.100.0\"\ntargets = [\"wasm32v1-none\"]\n";
const LIBDIR: &str = "/other/lib/rustlib/wasm32v1-none/lib";

#[test]
fn doctor_finds_a_target_the_toolchain_file_names_and_the_compiler_has_not_installed() {
    let fake = Fake::clean()
        .with_file(TOOLCHAIN, NAMED)
        .answering("--print target-libdir", exits(0, &format!("{LIBDIR}\n")));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] rust-toolchain.toml:3: The target `wasm32v1-none` that `targets` names is not installed for the compiler in use: `rustc --print target-libdir --target wasm32v1-none` names a folder that holds nothing. — fix: Install it with `rustup target add wasm32v1-none`. Or remove it from `targets` in `rust-toolchain.toml` in the change that stops building for it."
        ]
    );
}

#[test]
fn doctor_passes_a_target_whose_crates_are_installed() {
    let fake = Fake::clean()
        .with_file(TOOLCHAIN, NAMED)
        .with_file(&format!("{LIBDIR}/libcore.rlib"), "")
        .answering("--print target-libdir", exits(0, &format!("{LIBDIR}\n")));

    let run = run("doctor", &fake);

    assert_eq!((run.exit, run.out), (Exit::Clean, Vec::<String>::new()));
    assert_eq!(
        fake.lines("--print target-libdir"),
        ["rustc --print target-libdir --target wasm32v1-none"]
    );
}
