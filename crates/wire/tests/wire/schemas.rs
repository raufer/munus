// SPDX-License-Identifier: Apache-2.0
//! Each committed schema against its type, and the committed registry against the registry.
//!
//! The staleness tests and the compatibility tests differ. After a change
//! that an older client can read, only the first fails, and the example
//! `schemas` rewrites the file. After a break both fail, and the example
//! refuses to rewrite it, so both keep failing. A file rewritten by hand after
//! a break is fresh, and the compatibility test cannot see the change once the
//! file holds it.

use munus_wire::{CodeEntry, Description, ReasonEntry};
use serde_json::Value;

use crate::{compat, derived, registry};

/// Each published shape's committed schema, by its name.
const COMMITTED: [(&str, &str); 2] = [
    ("output", include_str!("../../schemas/output.v1.json")),
    (
        "description",
        include_str!("../../schemas/description.v1.json"),
    ),
];

/// The committed registry, version 1.
const REGISTRY: &str = include_str!("../../registry.v1.json");

#[test]
fn every_published_shape_has_one_committed_schema_which_the_crate_gives() {
    let committed: Vec<&str> = COMMITTED.iter().map(|(name, _)| *name).collect();
    assert_eq!(committed, derived::NAMES);
    assert_eq!(
        [munus_wire::OUTPUT_SCHEMA, munus_wire::DESCRIPTION_SCHEMA_V1],
        [COMMITTED[0].1, COMMITTED[1].1]
    );
}

#[test]
fn each_committed_schema_is_the_one_its_type_derives() {
    for (name, committed) in COMMITTED {
        let text = derived::text(&derived::schema(name).unwrap()).unwrap();
        assert!(
            committed == text,
            "`crates/wire/schemas/{name}.v1.json` is not the schema that its type derives. \
             Run `cargo run -p munus-wire --example schemas`, which rewrites it when an older client \
             can read the change and refuses otherwise."
        );
    }
}

#[test]
fn a_client_written_against_each_committed_schema_reads_what_its_type_describes() {
    for (name, committed) in COMMITTED {
        let committed = serde_json::from_str(committed).unwrap();
        let breaks = compat::breaks(&committed, &derived::schema(name).unwrap());
        assert!(
            breaks.is_empty(),
            "`{name}` breaks a client written against `crates/wire/schemas/{name}.v1.json` (OUT-003): {breaks:#?}"
        );
    }
}

#[test]
fn the_committed_registry_is_the_registry() {
    let text = derived::text(&derived::registry()).unwrap();
    assert!(
        REGISTRY == text,
        "`crates/wire/registry.v1.json` is not the registry. Run `cargo run -p munus-wire --example schemas`, \
         which rewrites it when an older client can read the change and refuses otherwise."
    );
}

#[test]
fn a_client_written_against_the_committed_registry_reads_the_registry() {
    let committed = serde_json::from_str(REGISTRY).unwrap();
    let breaks = registry::registry_breaks(&committed, &derived::registry());
    assert!(
        breaks.is_empty(),
        "the registry breaks a client written against `crates/wire/registry.v1.json`: {breaks:#?}"
    );
}

#[test]
fn every_entry_of_the_committed_registry_is_what_describe_gives_and_is_written_back_as_it_is() {
    let registry: Value = serde_json::from_str(REGISTRY).unwrap();
    for (list, kind) in [("codes", "code"), ("reasons", "reason")] {
        let entries = registry[list].as_array().unwrap();
        assert!(!entries.is_empty(), "the registry has no {list}");
        for entry in entries {
            let line = serde_json::json!({ kind: entry }).to_string();
            let described: Description = serde_json::from_str(&line).unwrap();
            assert_eq!(serde_json::to_string(&described).unwrap(), line);
        }
    }
    let codes: Vec<CodeEntry> = serde_json::from_value(registry["codes"].clone()).unwrap();
    let reasons: Vec<ReasonEntry> = serde_json::from_value(registry["reasons"].clone()).unwrap();
    assert_eq!(codes.len(), munus_wire::Code::ALL.len());
    assert_eq!(reasons.len(), munus_wire::Reason::ALL.len());
}
