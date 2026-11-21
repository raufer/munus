// SPDX-License-Identifier: Apache-2.0
//! P10 at a resource (§3.3, rule 3; §11): what a resource that keeps the largest token it has
//! seen accepts, held over every sequence of tokens drawn from a small set, by a law that states
//! its terms itself and takes the resource's function as an argument, so that a wrong one can be
//! shown to break it.

use munus_kernel::seats::token::{Seen, shown};
use munus_kernel::shape::ledger::{Generation, Revision};
use munus_kernel::shape::seats::Token;

/// What a resource does with a token, as a function under the law.
type Resource = fn(Seen, Token) -> (bool, Seen);

/// Every token of the generations 1 and 2, of one place with the revisions 1 to 3, or ordering
/// nothing.
fn tokens() -> Vec<Token> {
    let mut all = Vec::new();
    for generation in [Generation(1), Generation(2)] {
        all.push(Token {
            generation,
            revision: None,
        });
        for revision in 1..=3 {
            all.push(Token {
                generation,
                revision: Some(Revision(revision)),
            });
        }
    }
    all
}

/// Every sequence of `length` tokens of `tokens()`.
fn sequences(length: usize) -> Vec<Vec<Token>> {
    let mut all = vec![Vec::new()];
    for _ in 0..length {
        all = all
            .into_iter()
            .flat_map(|before| {
                tokens().into_iter().map(move |token| {
                    let mut next = before.clone();
                    next.push(token);
                    next
                })
            })
            .collect();
    }
    all
}

/// P10 at a resource over `shown` in order: it never accepts a token of an earlier generation than
/// one it has accepted, nor a token of one place below one of one place it has accepted in the
/// same generation, a later holder; and it accepts every other, so that refusing all keeps no law.
fn fenced(resource: Resource, shown: &[Token]) -> Result<(), String> {
    let mut seen = Seen::default();
    let mut accepted: Vec<Token> = Vec::new();
    for token in shown {
        let older = accepted.iter().any(|before| {
            before.generation > token.generation
                || before.generation == token.generation
                    && matches!((before.revision, token.revision), (Some(a), Some(b)) if a > b)
        });
        let (taken, after) = resource(seen, *token);
        if taken == older {
            return Err(format!(
                "P10: after {accepted:?} the resource {} {token:?}",
                if taken { "accepts" } else { "refuses" }
            ));
        }
        if taken {
            accepted.push(*token);
        }
        seen = after;
    }
    Ok(())
}

/// A resource that keeps the largest token it has seen accepts exactly the tokens P10 lets it.
///
/// Scenario: every sequence of up to four tokens of generations 1 and 2, of one place with the
/// revisions 1 to 3 or ordering nothing, shown in order to a resource that has seen nothing
/// (§3.3, rule 3; §11, P10).
///
/// Expected behavior:
/// - it never accepts a token of an earlier generation than one it accepted, nor one of one place
///   below one of one place it accepted in the same generation, and accepts every other.
#[test]
fn a_resource_accepts_exactly_the_tokens_that_fencing_lets_it() {
    for length in 1..=4 {
        for shown_in_order in sequences(length) {
            assert_eq!(fenced(shown, &shown_in_order), Ok(()), "{shown_in_order:?}");
        }
    }
}

/// A resource that accepts every token, or refuses every token that orders nothing, breaks the law.
///
/// Scenario: the same sequences, shown to a resource that accepts all, and to one that refuses a
/// token ordering nothing (§3.3, rule 3; §11, P10).
///
/// Expected behavior:
/// - for each, some sequence breaks the law.
#[test]
fn a_wrong_resource_is_found_by_the_law_it_breaks() {
    let wrong: [Resource; 2] = [
        |seen, _| (true, seen),
        |seen, token| match token.revision {
            None => (false, seen),
            Some(_) => shown(seen, token),
        },
    ];
    for resource in wrong {
        let broken = (1..=4).any(|length| {
            sequences(length)
                .iter()
                .any(|sequence| fenced(resource, sequence).is_err())
        });
        assert!(broken);
    }
}
