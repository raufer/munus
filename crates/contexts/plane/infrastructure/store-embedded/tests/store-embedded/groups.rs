// SPDX-License-Identifier: Apache-2.0
//! The storage suite's two groups on the store in memory, each called by its name and its run
//! asserted whole: the clauses held, none left unrun for a lack, and each clause broken on what
//! the store has not built.

use store_suite::{Broken, beside, ledger};

use crate::factory::{Places, drive};

/// Returns each broken clause's name, holding that what broke it is a call not built.
fn not_built(broken: &[&Broken]) -> Vec<&'static str> {
    for each in broken {
        assert!(each.found.contains("answered `not_built`"), "{each}");
    }
    broken.iter().map(|each| each.clause).collect()
}

/// Every clause of a step holds on the store in memory but the two on what it has not built.
///
/// Scenario: the storage suite's group of a step, run whole by its name on places in memory
/// whose clock runs back on every read: the reads by id and by party, the store's time and the
/// commit are built, and a fact's due time and its regions are not (§9, clauses 1, 2, 3 and 10).
///
/// Expected behavior:
/// - the nineteen clauses that need only what is built hold, in the group's order, those of
///   several writers at once among them;
/// - no clause is left unrun for a capability the store lacks;
/// - the clause on a fact past its due time and the clause on the read by region break, each on
///   a call answered `not_built`.
#[test]
fn every_clause_of_a_step_holds_in_memory_but_the_two_on_what_it_has_not_built() {
    let factory = Places::named("a step");

    let run = drive(ledger::every(&factory));

    assert_eq!(
        run.held(),
        [
            "spaces_are_ordered_apart",
            "revisions_are_contiguous_from_one",
            "a_step_lands_whole_or_not_at_all",
            "a_commit_on_a_moved_head_is_refused",
            "a_step_of_another_era_is_refused",
            "the_commit_checks_in_the_port_s_order",
            "racing_connections_one_lands",
            "retrying_writers_are_serialised",
            "no_reader_sees_part_of_a_step",
            "a_reader_sees_one_revision_throughout",
            "time_and_pairs_never_run_back",
            "an_id_is_held_once_per_author",
            "an_entry_never_changes",
            "entries_read_back_byte_for_byte",
            "an_entry_reads_whole_without_its_content",
            "the_chain_reads_back_whole",
            "acknowledged_commits_outlive_their_connection",
            "a_read_by_id_answers_the_fact_or_the_entries_under_it",
            "a_read_by_party_answers_the_facts_that_name_it",
        ],
        "{run}"
    );
    assert_eq!(run.lacked(), [], "{run}");
    assert_eq!(
        not_built(&run.broken()),
        [
            "the_store_ends_no_fact_by_itself",
            "a_read_by_region_answers_the_facts_whose_regions_overlap",
        ]
    );
}

/// Every clause of what takes no revision breaks on the store in memory, which has not built it.
///
/// Scenario: the storage suite's group of what takes no revision, run whole by its name on
/// places in memory: a signal's last value, a refusal's count and the last time the plane could
/// admit are not built, nor a commit that rests on a signal (§1.3; §9, clause 7).
///
/// Expected behavior:
/// - no clause holds, and none is left unrun for a capability the store lacks;
/// - each of the six clauses breaks, in the group's order, on a call answered `not_built`.
#[test]
fn every_clause_of_what_takes_no_revision_breaks_in_memory_on_what_it_has_not_built() {
    let factory = Places::named("beside");

    let run = drive(beside::every(&factory));

    assert_eq!(run.held(), Vec::<&str>::new(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
    assert_eq!(
        not_built(&run.broken()),
        [
            "a_signal_keeps_its_last_value",
            "a_signal_takes_no_revision",
            "a_refusal_is_counted_and_takes_no_revision",
            "a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged",
            "the_last_time_the_plane_could_admit_is_kept_beside_the_ledger",
            "refusals_and_signals_from_writers_at_once_are_each_kept",
        ]
    );
}
