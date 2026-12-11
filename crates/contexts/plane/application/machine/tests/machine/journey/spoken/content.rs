// SPDX-License-Identifier: Apache-2.0
//! What a message a pull shows says, in the wire's words: the content its act carried, which the
//! store keeps as the bytes the JSON library wrote, read back as JSON; nothing, where the act
//! carried no content; and a stop, where the bytes are no JSON text.

use munus_machine::{Admission, Failed};

use super::signals::{kept, signalled, taken};
use super::spoken;
use crate::space::{agent, answered, made, principal, send};

/// Ana's send to `agent/bo` whose content is an object, which opens `task-5`.
const AN_OBJECT: &str = r#"{"id":"a3","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":{"q":"which branch?","n":3}}"#;

/// Bo's take of the task `task`, under the id `id`, as the wire writes it.
fn taking(id: &str, task: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
    )
}

/// A shown message's text is the content its act carried, read back as JSON, and none where the
/// act carried none; a pull that would show bytes that are no JSON text stops as not built and
/// keeps nothing.
///
/// Scenario: a space where bo took `task-1` and `task-2`, each sent through the wire. Then ana
/// sends bo, as the kernel's act, `task-3` with no bytes of content, and `task-4` with the bytes
/// `content`, which are no JSON text; and through the wire `task-5`, whose content is the object
/// `{"q":"which branch?","n":3}`. Bo takes the three through the wire, then pulls through the
/// wire `task-3` and `task-5` into `u`, and `task-4` into `v`.
///
/// Expected behavior:
/// - the first pull shows `task-3` with no text and `task-5` with the object, in its order, as its
///   text, written as the wire writes it;
/// - the second stops as not built, saying that the content kept with `task-4`'s message,
///   `message-4`, is no JSON text the wire carries;
/// - no turn fetched `task-4`.
#[test]
fn a_shown_message_s_text_is_its_act_s_content_read_back_as_json() {
    let mut world = taken("content-text");
    let nothing = made(
        "ana",
        Some(agent("ana")),
        "e1",
        send(agent("bo"), "nothing"),
    );
    let landed = answered(world.machine.admit(&principal("ana"), &nothing, b""));
    assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    let raw = world.act("ana", Some(agent("ana")), send(agent("bo"), "raw"));
    assert!(matches!(raw, Ok(Admission::Landed { .. })), "{raw:?}");
    assert!(spoken(&world, "ana", AN_OBJECT).is_ok());
    for (id, task) in [("b4", "task-3"), ("b5", "task-4"), ("b6", "task-5")] {
        assert!(spoken(&world, "bo", &taking(id, task)).is_ok(), "{task}");
    }

    let shown = kept(signalled(
        &world,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-3","task-5"]}}"#,
    ));
    let stopped = signalled(
        &world,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"v","tasks":["task-4"]}}"#,
    );

    assert_eq!(
        shown,
        r#"{"pull":{"turn":"u","shown":[{"task":"task-3","message":{"author":"agent/ana"}},{"task":"task-5","message":{"author":"agent/ana","text":{"q":"which branch?","n":3}}}]}}"#
    );
    let Err(Failed::NotBuilt(words)) = &stopped else {
        panic!("the pull of `task-4` came to {stopped:?}");
    };
    assert!(
        words.starts_with(
            "the content kept with the message `message-4` is no JSON text the wire carries: "
        ),
        "{words}"
    );
    assert_eq!(world.shown("task-4"), Vec::new());
}
