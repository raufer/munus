// SPDX-License-Identifier: Apache-2.0
//! What each reason says, in the plane's own words: its message, its usual causes and its fix, one
//! text of each for a reason. A fix never repeats its message. It is safe to follow in every case its
//! reason covers, since who follows it may not know which of them it met: it speaks of what was
//! refused alone, and branches only on what one read shows. What may have gone wrong is the
//! message's and the causes' to say.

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
        Reason::Unauthenticated => "The server did not let the call in.",
        Reason::ForeignHost => "The call named a host other than `127.0.0.1` or `localhost`.",
        Reason::UnknownRoute => "No route of the API has this path.",
        Reason::WrongMethod => "The route takes no call of this method.",
        Reason::TooLarge => "The call's body is longer than the server takes.",
        Reason::Malformed => "The call is not in the form that its route takes.",
        Reason::UnknownSpace => "The server serves no space of this name.",
        Reason::NotBuilt => "The plane has not built what the call asks for.",
        Reason::Unavailable => {
            "The plane's store did not answer, and what was asked may or may not have been done."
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
            "The registration at the seat was never taken, was released, or ran out, by its term or its lease; the act was made as `owner` by another principal, or by the owner where only a seat makes it, as a `send`; the hold was released or ran out before the act; or the seat, the hold or the task was mistyped, and names another's."
        }
        Reason::Unauthenticated => {
            "The call carried no `authorization` header, one not written `Bearer <token>`, or a token the server did not make: another server's, or one from before a restart in memory, which makes a new token."
        }
        Reason::ForeignHost => {
            "The call named no host, or came through another name for this machine, as a web page's own name does once its address is rebound here, or through a proxy that rewrote `Host`."
        }
        Reason::UnknownRoute => {
            "A word of the path is misspelt, its version `/v1/` is missing, or the route belongs to another version of `munus`."
        }
        Reason::WrongMethod => {
            "The call was a `GET` of a route that takes `POST`, or of another method than the route takes."
        }
        Reason::TooLarge => {
            "An act carries a whole file, a long log or a large result as its content, or the client sent more than the body it declared."
        }
        Reason::Malformed => {
            "The body is not JSON, or not the route's shape: a field missing or of another type, or an `as` that is neither a seat nor `owner`; the header `munus-principal` is missing or not text; or a parameter lies outside its range."
        }
        Reason::UnknownSpace => {
            "The space is misspelt, or the server was started with another `--space`: a server serves one space."
        }
        Reason::NotBuilt => {
            "The call uses an act, a form, a value, a read or a thing that this version does not take yet, or the plane refused it for a reason that the registry does not hold yet; `stop` says which."
        }
        Reason::Unavailable => {
            "The store was busy or stopped, the answer to a commit was lost, or the server was stopping."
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
            "Read the seat the act is made as, as that seat. If that shows nothing, take the seat once, then make the act again. If it shows the seat, or the act is made as `owner`, give the act up."
        }
        Reason::Unauthenticated => {
            "Send the token from the server's `server.ready` line as `authorization: Bearer <token>`, and make the call again."
        }
        Reason::ForeignHost => {
            "Call the server at `127.0.0.1` or `localhost`, on the port that its `server.ready` line gives."
        }
        Reason::UnknownRoute => {
            "Call a route of the API's version 1: `/v1/spaces/<space>/` then `acts`, `signals`, `reads` or `waits`; or `/livez` or `/readyz`."
        }
        Reason::WrongMethod => {
            "Make the call again with the method that the answer's `Allow` header names."
        }
        Reason::TooLarge => {
            "Send a body of at most `bound` bytes; for a long content, send where its reader can fetch it instead."
        }
        Reason::Malformed => "Correct the call where `said` points, then send it again.",
        Reason::UnknownSpace => "Call the space that the server's `server.ready` line names.",
        Reason::NotBuilt => {
            "Give the call up: made again, it meets the same stop until a version of `munus` builds what `stop` names."
        }
        Reason::Unavailable => {
            "Make the same call again, unchanged, after a pause: an act sent again under its id is answered as it was recorded."
        }
    }
}
