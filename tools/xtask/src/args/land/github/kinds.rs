// SPDX-License-Identifier: Apache-2.0
//! GitHub's own kinds, each a sum that its answer is read into: a pull
//! request's state, what an account is to the repository, the event that
//! started a run, a run's status, and how a run or a job concluded.
//!
//! GitHub may add a member to any of them. So each sum keeps one member for
//! a text that the tool does not know, with the text, and a check matches
//! its sum whole: no check passes on a member the tool does not know, and
//! the refusal says the text. The members are those GitHub documents for its
//! REST interface (a run, a job) and its GraphQL one (a pull request, a
//! comment), spelt as each writes them; of the events, those that the
//! workflow `ci` answers, and any other is a text the tool does not know.

/// Writes one of GitHub's kinds from one list: its sum, with a member for a
/// text the tool does not know; `read`, from GitHub's text; and `said`, the
/// text again.
macro_rules! kind {
    ($(#[$meta:meta])* $kind:ident { $($(#[$doc:meta])* $member:ident => $text:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($(#[$doc])* $member,)+
            /// A text that the tool does not know, as GitHub gave it.
            Unknown(String),
        }

        impl $kind {
            /// Returns the member that GitHub writes as `text`.
            #[must_use]
            pub fn read(text: &str) -> Self {
                match text {
                    $($text => Self::$member,)+
                    other => Self::Unknown(other.to_owned()),
                }
            }

            /// Returns the text that GitHub writes for the member.
            #[must_use]
            pub fn said(&self) -> &str {
                match self {
                    $(Self::$member => $text,)+
                    Self::Unknown(text) => text,
                }
            }
        }
    };
}

kind! {
    /// Names a pull request's state.
    State {
        /// It can still merge.
        Open => "OPEN",
        /// It was closed without merging.
        Closed => "CLOSED",
        /// It merged.
        Merged => "MERGED",
    }
}

kind! {
    /// Names what an account is to the repository.
    Association {
        /// An owner of the repository.
        Owner => "OWNER",
        /// A member of the organisation that owns the repository.
        Member => "MEMBER",
        /// Someone invited to work on the repository.
        Collaborator => "COLLABORATOR",
        /// Someone who has a commit in the repository.
        Contributor => "CONTRIBUTOR",
        /// Someone with no commit in the repository yet.
        FirstTimeContributor => "FIRST_TIME_CONTRIBUTOR",
        /// Someone with no commit in any repository yet.
        FirstTimer => "FIRST_TIMER",
        /// A placeholder for a user that was never claimed.
        Mannequin => "MANNEQUIN",
        /// No one to the repository.
        Stranger => "NONE",
    }
}

kind! {
    /// Names the event that started a run.
    Event {
        /// A pull request, opened, pushed to or edited.
        PullRequest => "pull_request",
        /// A push to a branch.
        Push => "push",
        /// The schedule.
        Schedule => "schedule",
        /// A person, by hand.
        WorkflowDispatch => "workflow_dispatch",
    }
}

kind! {
    /// Names where a run stands.
    Status {
        /// It has ended, and has a conclusion.
        Completed => "completed",
        /// It is running.
        InProgress => "in_progress",
        /// It waits for a runner.
        Queued => "queued",
        /// It was asked for, and is not queued yet.
        Requested => "requested",
        /// It waits for an approval or a rule.
        Waiting => "waiting",
        /// It waits for a place among the runs that may run at once.
        Pending => "pending",
    }
}

kind! {
    /// Names how a run or a job ended.
    Conclusion {
        /// It succeeded.
        Success => "success",
        /// It failed.
        Failure => "failure",
        /// It was cancelled.
        Cancelled => "cancelled",
        /// It did not run.
        Skipped => "skipped",
        /// It ran past its time.
        TimedOut => "timed_out",
        /// It waits for someone to act.
        ActionRequired => "action_required",
        /// It ended with neither success nor failure.
        Neutral => "neutral",
        /// GitHub gave up on it.
        Stale => "stale",
        /// It could not start.
        StartupFailure => "startup_failure",
    }
}

#[cfg(test)]
mod tests {
    use super::{Association, Conclusion, Event, State, Status};

    /// A text that GitHub writes for a kind is read as its member, and a text the tool does not know is kept as it came.
    ///
    /// Scenario: one text of each of GitHub's five kinds as GitHub writes it,
    /// `MERGED`, `MEMBER`, `pull_request`, `in_progress` and `timed_out`;
    /// then, of each kind, a text that names no member: the same word in the
    /// other case, an event the workflow does not answer, and a word that
    /// GitHub may add later.
    ///
    /// Expected behavior:
    /// - the five texts are read as `Merged`, `Member`, `PullRequest`,
    ///   `InProgress` and `TimedOut`, and each says its text again;
    /// - `merged`, `member`, `pull_request_target`, `IN_PROGRESS` and
    ///   `paused` are each read as the member for a text the tool does not
    ///   know, which keeps the text.
    #[test]
    fn a_text_github_writes_is_read_as_its_member_and_one_the_tool_does_not_know_is_kept() {
        assert_eq!(State::read("MERGED"), State::Merged);
        assert_eq!(Association::read("MEMBER"), Association::Member);
        assert_eq!(Event::read("pull_request"), Event::PullRequest);
        assert_eq!(Status::read("in_progress"), Status::InProgress);
        assert_eq!(Conclusion::read("timed_out"), Conclusion::TimedOut);
        assert_eq!(
            (
                State::Merged.said(),
                Association::Member.said(),
                Event::PullRequest.said(),
                Status::InProgress.said(),
                Conclusion::TimedOut.said()
            ),
            (
                "MERGED",
                "MEMBER",
                "pull_request",
                "in_progress",
                "timed_out"
            )
        );

        assert_eq!(State::read("merged"), State::Unknown("merged".to_owned()));
        assert_eq!(
            Association::read("member"),
            Association::Unknown("member".to_owned())
        );
        assert_eq!(
            Event::read("pull_request_target"),
            Event::Unknown("pull_request_target".to_owned())
        );
        assert_eq!(
            Status::read("IN_PROGRESS"),
            Status::Unknown("IN_PROGRESS".to_owned())
        );
        assert_eq!(
            Conclusion::read("paused"),
            Conclusion::Unknown("paused".to_owned())
        );
        assert_eq!(Conclusion::read("paused").said(), "paused");
    }
}
