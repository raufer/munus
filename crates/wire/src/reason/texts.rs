// SPDX-License-Identifier: Apache-2.0
//! What each reason says, in the plane's own words: its message, its usual causes and its fix, one
//! text of each for a reason. A fix never repeats its message. It is safe to follow in every case its
//! reason covers, since who follows it may not know which of them it met: it speaks of what was
//! refused alone, and branches only on what one read shows or on which act or pull was refused,
//! which its maker knows. What may have gone wrong is the message's and the causes' to say.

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
            "The principal does not attend the seat the act is made as, or may not make the act as `owner`; or the hold the act names has ended, or is not that seat's; or the task the act would take is neither at that seat nor at one that seat holds."
        }
        Reason::NotCustodian => {
            "The principal does not have the task in custody as the seat the act is made as."
        }
        Reason::NotOwed => "The principal did not send the task that the act would cancel.",
        Reason::NoSuchTurn => {
            "The act names a turn that the principal has not pulled, as the seat the act is made as, since it last took that seat, or that it has already attended."
        }
        Reason::NotHeld => {
            "The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing."
        }
        Reason::FetchUnnamed => "The pull names no task.",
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
            "The registration at the seat was never taken, was released, or ran out, by its term or its lease; the act was made as `owner` by another principal, or by the owner where only a seat makes it, as a `send`; the hold was released or ran out before the act; or the seat, the hold or the task was mistyped, and names another's."
        }
        Reason::NotCustodian => {
            "The task has ended, as by a `cancel` or its deadline; it was released, or the hold it was taken under ended, and it is another's to act on since; another principal took it, or the same one as another seat; it is at a seat that the act's seat neither is nor holds; a `refuse` came before its take, at a seat that parties hold; or its id was mistyped, and names another's."
        }
        Reason::NotOwed => {
            "The act is a `cancel` by the party the task was sent to, by a principal that took the sender's seat since, by a third party, or by the space's owner as `owner`; or the task's id was mistyped, and names another's."
        }
        Reason::NoSuchTurn => {
            "The turn was attended before, under another act's id; the seat was taken again since the pull, as by a session that started anew, which ends every turn open there; the turn was pulled as another seat, or by another principal; its pull was never made, or was refused; or its name was mistyped."
        }
        Reason::NotHeld => {
            "The task was never taken; it has ended, as by a `cancel` since an earlier pull whose answer was lost; it was released, or the hold it was taken under ended; another has it, or the puller took it as another seat; it is at another seat than the one pulled at; or its id was mistyped."
        }
        Reason::FetchUnnamed => {
            "The list of tasks is empty: the client found no task to show, or expected a pull to fetch whatever waits at the seat, which a pull never does."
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
            "Read the seat the act is made as, as that seat. If that shows nothing and the seat is your own, take it once, then make the act again. Otherwise, or if made as `owner`, give the act up."
        }
        Reason::NotCustodian => {
            "Give the act up: the task is not yours as that seat, or is no longer."
        }
        Reason::NotOwed => "Give the act up: only the principal that sent a task cancels it.",
        Reason::NoSuchTurn => {
            "Give an `attend` up. Make a `send` again naming another turn that you have open, or the turn `none`."
        }
        Reason::NotHeld => {
            "Give up a pull of one task. Make a pull of several again in the same turn, a task at a time, giving up each refused."
        }
        Reason::FetchUnnamed => {
            "Make the pull again naming the tasks it is to fetch, or give it up where there is none."
        }
    }
}
