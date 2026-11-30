// SPDX-License-Identifier: Apache-2.0
//! What differs between the hosts of an agent's session, in one place: the
//! name each gives an event, its matcher and its timeout, the fields of the
//! payload that decide, the shape of each reply, and the line of the
//! settings that runs the tool, which is the one built in the checkout's
//! own `target`.
//!
//! **A hook's line answers only where the tool answered.** It has one
//! shape for every event: it runs `target/debug/xtask` of the folder the
//! session started in, and no other build folder's; it always exits 0; and
//! it prints what the tool printed on standard output only where the tool
//! itself exited 0. Standard error is dropped whole, since the command
//! replies on standard output alone: by a redirection on a group, and never
//! by `exec`, since where the null device cannot be opened a shell ends at
//! a failed `exec` with an exit of its own, and passes over a group and
//! goes on to the line's `exit 0`. So where no tool is there, where the
//! tool was built before it had `hook`, where it crashes and where it is
//! being written as it starts, the hook does nothing. A host reads an exit
//! of 2 as a refusal: a line that passed the tool's exit on would, over a
//! tool that does not know `hook`, refuse every shell command and every
//! stop until a person built the tool again.
//!
//! One host is built, Claude Code. Its facts are those of its published
//! reference for hooks: `SessionStart` adds what a hook prints to the
//! model's context; `PreToolUse` refuses a tool's call by a
//! `permissionDecision` of `deny`; `Stop` continues the turn by a `decision`
//! of `block`, and says with `stop_hook_active` that it already did; a
//! `systemMessage` is shown to the person alone; a timeout is in seconds.
//!
//! A second host adds a member of [`Host`], its three rows, its two readers
//! of a payload and its replies: each is a `match` over `Host` with no
//! wildcard arm, so the compiler names every place.

use serde_json::{Value, json};

/// Names a host of an agent's session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    /// Claude Code.
    Claude,
}

/// Names a moment of a session that the tool answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The session starts, or its context was compacted.
    Start,
    /// Before a shell command.
    Shell,
    /// The agent is about to end its turn.
    Stop,
}

/// Names what a hook answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// Nothing: the event passes.
    Pass,
    /// Words for the agent: a refusal of a shell command, one more round at
    /// a stop, or context at a start.
    Agent(String),
    /// One line for the person alone; the event passes.
    Person(String),
}

/// Holds how a host wires one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wired {
    /// The event.
    pub event: Event,
    /// The host's name for it.
    pub name: &'static str,
    /// What the host matches before it runs the hook; none where the event
    /// takes none.
    pub matcher: Option<&'static str>,
    /// The seconds after which the host gives the hook up.
    pub timeout: u64,
}

/// The seconds that Claude Code gives the stop: the stop's own limit of 90,
/// and half a minute for the calls of git before it, the kill and the
/// reply. A test holds it above that limit.
pub const STOP_TIMEOUT: u64 = 120;

/// What Claude Code wires, an event a row.
pub const CLAUDE: [Wired; 3] = [
    Wired {
        event: Event::Start,
        name: "SessionStart",
        matcher: Some("startup|resume|clear|compact"),
        timeout: 10,
    },
    Wired {
        event: Event::Shell,
        name: "PreToolUse",
        matcher: Some("Bash"),
        timeout: 10,
    },
    Wired {
        event: Event::Stop,
        name: "Stop",
        matcher: None,
        timeout: STOP_TIMEOUT,
    },
];

/// The build folder whose tool answers a checkout's hooks, from the
/// checkout's root: its own, and no other.
pub const TARGET: &str = "target";

/// Holds what a host's payload says of a shell command that is about to
/// run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    /// The command, as typed.
    pub command: String,
    /// The folder it would run in.
    pub cwd: String,
}

impl Event {
    /// Returns the event's word on the command line.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Shell => "shell",
            Self::Stop => "stop",
        }
    }

    /// Returns the event that `word` names, if any.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        [Self::Start, Self::Shell, Self::Stop]
            .into_iter()
            .find(|event| event.word() == word)
    }
}

impl Host {
    /// Returns the host's word on the command line.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Claude => "claude",
        }
    }

    /// Returns the host that `word` names, if any.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        [Self::Claude].into_iter().find(|host| host.word() == word)
    }

    /// Returns the variable in which the host gives the folder its session
    /// started in.
    #[must_use]
    pub const fn project(self) -> &'static str {
        match self {
            Self::Claude => "CLAUDE_PROJECT_DIR",
        }
    }

    /// Returns the host's rows, an event each.
    #[must_use]
    pub const fn wired(self) -> &'static [Wired] {
        match self {
            Self::Claude => &CLAUDE,
        }
    }

    /// Returns the line of the settings that answers `event`, in the one
    /// shape that the module's text states: the tool's reply is kept until
    /// the tool has exited, and it is printed only after an exit of 0 and
    /// only where there is one; what that group writes on standard error is
    /// dropped by a redirection on the group; and the line's last word is
    /// its exit of 0.
    #[must_use]
    pub fn line(self, event: Event) -> String {
        format!(
            "{{ out=$(\"${}/{}/debug/xtask\" hook {} --host {}) && [ -n \"$out\" ] && printf '%s\\n' \"$out\"; }} 2>/dev/null; exit 0",
            self.project(),
            TARGET,
            event.word(),
            self.word()
        )
    }

    /// Returns the `hooks` object of the host's settings, as its rows give
    /// it.
    #[must_use]
    pub fn settings(self) -> Value {
        let mut hooks = serde_json::Map::new();
        for wired in self.wired() {
            let command = json!({
                "type": "command",
                "command": self.line(wired.event),
                "timeout": wired.timeout,
            });
            let entry = match wired.matcher {
                Some(matcher) => json!({"matcher": matcher, "hooks": [command]}),
                None => json!({"hooks": [command]}),
            };
            hooks.insert(wired.name.to_owned(), json!([entry]));
        }
        Value::Object(hooks)
    }

    /// Reads the shell command of a payload.
    ///
    /// # Errors
    ///
    /// Returns why the payload cannot be read, as a clause.
    pub fn typed(self, payload: &str) -> Result<Typed, String> {
        let value = parsed(payload)?;
        match self {
            Self::Claude => {
                let command = value
                    .pointer("/tool_input/command")
                    .and_then(Value::as_str)
                    .ok_or("it holds no `tool_input.command`")?;
                let cwd = value.get("cwd").and_then(Value::as_str).unwrap_or_default();
                Ok(Typed {
                    command: command.to_owned(),
                    cwd: cwd.to_owned(),
                })
            }
        }
    }

    /// Reads whether a stop's payload says that the turn was already
    /// continued by a hook.
    ///
    /// # Errors
    ///
    /// Returns why the payload cannot be read, as a clause.
    pub fn again(self, payload: &str) -> Result<bool, String> {
        let value = parsed(payload)?;
        match self {
            Self::Claude => Ok(value
                .get("stop_hook_active")
                .and_then(Value::as_bool)
                .unwrap_or(false)),
        }
    }

    /// Returns the lines that give `reply` to the host, for `event`.
    #[must_use]
    pub fn printed(self, event: Event, reply: &Reply) -> Vec<String> {
        let said = match (self, event, reply) {
            (Self::Claude, _, Reply::Pass) => return Vec::new(),
            (Self::Claude, _, Reply::Person(line)) => json!({"systemMessage": line}),
            (Self::Claude, Event::Start, Reply::Agent(text)) => return vec![text.clone()],
            (Self::Claude, Event::Shell, Reply::Agent(reason)) => json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason,
                }
            }),
            (Self::Claude, Event::Stop, Reply::Agent(reason)) => {
                json!({"decision": "block", "reason": reason})
            }
        };
        vec![said.to_string()]
    }
}

/// Reads a payload as a JSON object.
fn parsed(payload: &str) -> Result<Value, String> {
    let value: Value =
        serde_json::from_str(payload).map_err(|error| format!("it is no JSON: {error}"))?;
    if value.is_object() {
        Ok(value)
    } else {
        Err("it is no JSON object".to_owned())
    }
}
