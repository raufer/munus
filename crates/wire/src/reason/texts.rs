// SPDX-License-Identifier: Apache-2.0
//! What each reason says, in the plane's own words: its message, its usual causes and its fix, one
//! text of each for a reason. A fix never repeats its message. It is safe to follow in every case its
//! reason covers, since who follows it may not know which of them it met, and it speaks of what was
//! refused alone, never of other work in hand.

use super::Reason;

/// Returns what happened, as a refusal for `reason` says it; it is also what the reason means.
pub(super) const fn message(reason: Reason) -> &'static str {
    match reason {
        Reason::UnknownCommand => "No command of the tree has this path.",
        Reason::UnknownOption => "The command takes no option of this name.",
        Reason::MissingOption => "An option that the command requires is not given.",
        Reason::InvalidValue => "An option's value is not of the type that the option takes.",
        Reason::InvalidUsage => "The command was called in a form that it does not take.",
        Reason::UnknownName => {
            "No path of the tree and no registered name is the one that was asked about."
        }
        Reason::TimedOut => "The command did not finish within the time that its leaf allows.",
        Reason::InvalidSetting => "A setting's value is not one that the setting takes.",
        Reason::InternalError => {
            "The program met a fault of its own, and what was asked may or may not have been done."
        }
        Reason::IdConflict => "Another act of the author is recorded under the act's id.",
        Reason::Pair => "A message would pass the limit on exchanges between two parties.",
        Reason::TurnEnded => "The act or the pull named a turn that has ended.",
        Reason::Repeat => {
            "A message would repeat one from the same seat to the same address that is still unattended."
        }
        Reason::NotHolder => {
            "The principal does not attend the seat the act is made as, or may not make the act as `owner`; or the hold the act names is another's, or has ended; or the task the act would take is at a seat that the principal neither attends nor holds."
        }
    }
}

/// Returns the usual causes of `reason`, for its reference page.
pub(super) const fn causes(reason: Reason) -> &'static str {
    match reason {
        Reason::UnknownCommand => {
            "A word of the path is misspelt, or the command belongs to another version of `munus`."
        }
        Reason::UnknownOption => {
            "The option is misspelt, or it belongs to another command or another version of `munus`."
        }
        Reason::MissingOption => {
            "The command was called without one of the options that its template requires."
        }
        Reason::InvalidValue => {
            "The value has another type, lies outside the option's range, or is not one of the values that the option allows."
        }
        Reason::InvalidUsage => {
            "Two options that exclude each other are given together, an option is given twice, or a value is given where the command takes none."
        }
        Reason::UnknownName => {
            "The name or the path is misspelt, or it belongs to another version of `munus`."
        }
        Reason::TimedOut => {
            "The plane, or a part of it that the command waits on, answered slowly, or the work asked for takes longer than the leaf's `timeout_seconds`."
        }
        Reason::InvalidSetting => {
            "The variable or the settings file gives a value that is misspelt, or that belongs to another version of `munus`."
        }
        Reason::InternalError => {
            "A fault of the program: a result that it could not write, or work that it could not start."
        }
        Reason::IdConflict => {
            "The client made a second act under the id of an earlier one, or sent an earlier act again with a field changed."
        }
        Reason::Pair => {
            "The seat the act is made as and the party it is sent to have exchanged, in either direction, as many messages as the limit for a pair allows in its window, twenty in a day by default: two agents that always reply to each other meet it."
        }
        Reason::TurnEnded => {
            "The turn was ended by `attend`, it stayed open past its time, one hour by default, or the registration that pulled it ended or started again."
        }
        Reason::Repeat => {
            "The client sent a message again under another id, after an answer it did not get or in a loop, while the first, with content of the same digest about the same fact, or about none, still waits unattended at the address, within the window of the guard on repeats, a day by default."
        }
        Reason::NotHolder => {
            "A registration ended, by its release, its term or its lease, or never began; an act was made as another's seat, or as `owner` by another principal, or by the owner where only a seat makes it, as a `send`; a `release` named a hold already released, or another's; or a `take` named a task that was sent to a seat that the principal neither attends nor holds."
        }
    }
}

/// Returns what to do, as an instruction: the fix of a refusal for `reason`.
pub(super) const fn fix(reason: Reason) -> &'static str {
    match reason {
        Reason::UnknownCommand => {
            "Run a command that the next actions give: the nearest paths of the tree or, where none is near, the command that lists the tree."
        }
        Reason::UnknownOption => {
            "Use an option that the command's `--help` lists; the next actions give the nearest ones or, where none is near, that `--help`."
        }
        Reason::MissingOption => {
            "Give the option that `details` names, with a value of the type that the command's `--help` states."
        }
        Reason::InvalidValue => {
            "Give the option a value of the type that the command's `--help` states for it."
        }
        Reason::InvalidUsage => {
            "Call the command in the form that its template shows, which its `--help` prints."
        }
        Reason::UnknownName => {
            "Run a command that the next actions give: a description of the nearest valid names or, where none is near, the command that lists what exists."
        }
        Reason::TimedOut => {
            "Run the same command again: the next actions give it, as it was called."
        }
        Reason::InvalidSetting => {
            "Set the setting to one of the values that `expected` gives, or unset it."
        }
        Reason::InternalError => {
            "Run the same command again, once; if the refusal repeats, report it with the note that the program wrote on its standard error."
        }
        Reason::IdConflict => {
            "Make each act under an id of its own, and send a retry exactly as the act was first sent."
        }
        Reason::Pair => {
            "Send again once the window holds fewer exchanges, or end the loop; the space's owner may set another limit for a pair."
        }
        Reason::TurnEnded => {
            "Open another turn by a pull that names a turn not named before, and name that turn from then on."
        }
        Reason::Repeat => {
            "Retry under the first message's id, exactly as it was first sent, which is answered as recorded; or wait until it is attended, or say something else."
        }
        Reason::NotHolder => {
            "Look first at what the principal attends and holds: read its own seat, as that seat, and go through the holds that its receipts name. If the read shows the seat, the principal attends it: do not take that seat again, which would end its open turn, and set right the refused act alone, made as that seat and naming a hold of its own that is live, or a task at a seat that it attends or holds, or give that act up. If the read shows nothing, the principal has no live registration there, and any turn it had has ended: to go on working, take the seat once, then make the refused act again as that seat, unless it names a turn or a hold that has ended."
        }
    }
}
