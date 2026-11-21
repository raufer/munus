// SPDX-License-Identifier: Apache-2.0
//! What a seeded walk of the reference model and the kernel found beyond the kit's vectors, each
//! cut to the steps that show it and recorded from the model: a send to its sender's own seat that
//! the repeats guard does not count, and a take that crosses another hold.

use replay::kernel::KernelDriver;
use replay::replay::Replayed;
use replay::report::{self, Replay};

/// A send to its sender's own seat after a send of the same content to another address.
const OWN_SEAT: (&str, &str) = (
    "a-send-to-its-own-seat-after-the-same-content-elsewhere",
    include_str!("vectors/a-send-to-its-own-seat-after-the-same-content-elsewhere.jsonl"),
);

/// A binding of a seat of no upper end beside another seat's binding of it.
const CROSSING: (&str, &str) = (
    "a-binding-that-crosses-another-hold",
    include_str!("vectors/a-binding-that-crosses-another-hold.jsonl"),
);

/// Replays one of the tool's own vectors against the kernel's driver, as its file.
fn replayed((name, text): (&str, &str)) -> Replay {
    report::file(
        &mut KernelDriver,
        &format!("tests/replay/vectors/{name}.jsonl"),
        text,
    )
    .result
}

/// A send to the sender's own seat, after a send of the same content to another address, is no
/// repeat, and the kernel's driver admits it as the model does.
///
/// Scenario: the owner declares `agent` and `review`; p1 takes `agent/k1` and binds
/// `review/space` as that seat; p1 sends `b` to `review/space`, then `b` to `agent/k1`, its own
/// seat, which the model admits: the repeats guard counts what one seat sent to one address, and
/// the first task's address is `review/space`, not its sender (§6.7). The vector plants the second
/// send, which the driver once counted as a repeat of the first.
///
/// Expected behavior:
/// - the vector passes after its 6 steps.
#[test]
fn a_send_to_its_own_seat_after_the_same_content_elsewhere_is_no_repeat() {
    assert_eq!(
        replayed(OWN_SEAT),
        Replay::Replayed(Replayed::Passed { steps: 6 })
    );
}

/// A binding that crosses another hold is not built, and no longer differs from the model.
///
/// Scenario: the owner declares `agent` and `review`, whose `places` is `any`; p2 takes
/// `agent/k2` and binds `review/space` as that seat; p1 takes `agent/k1` and binds `review/space`
/// too, which the model admits and answers by serving a `crossing` to each holder's head (§4.6).
/// The vector plants that last take, which the kernel once admitted while serving nothing.
///
/// Expected behavior:
/// - the vector is out of scope at its line 7, step 6, where the kernel has not built a take that
///   crosses another hold, with no difference before it.
#[test]
fn a_binding_that_crosses_another_hold_is_not_built_and_no_longer_differs() {
    assert_eq!(
        replayed(CROSSING),
        Replay::Replayed(Replayed::OutOfScope {
            line: 7,
            at: "step 6".to_owned(),
            not_built:
                "act take: a take that crosses another hold, served to each holder as a `crossing`"
                    .to_owned(),
        })
    );
}
