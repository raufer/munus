// SPDX-License-Identifier: Apache-2.0
//! One call, from its head to its answer: who calls, its route and method, its principal and its
//! space, in that order; then its body, read within its bounds and as its route's shape; then the
//! machine's answer, through `Speak`, written as the wire writes it.
//!
//! The host comes first, for every call. Health answers without a token; every other call needs
//! it, so that a call that lacks it learns nothing more, whatever its path. A call answered before
//! its body is read, health or a refusal, has its body read off first (`body::read_off`). A wait is not served
//! yet: it stops as not built, which says that nothing changed, as a wait changes nothing.

use std::sync::Arc;

use hyper::body::Incoming;
use hyper::http::request::Parts;
use hyper::{Method, Request, Response};
use machine::{Acted, Heard, Speak};
use wire::{Act, Read, Signal, Text};

use crate::answer::{self, Mode};
use crate::body::{self, Cut};
use crate::bounds::Bounds;
use crate::caller::{self, Token};
use crate::refused::Refused;
use crate::route::{self, Call, Route};

/// What every connection of a server shares: the machine it asks, the token it lets calls in by,
/// the mode it states, and the bounds it holds callers to.
pub(crate) struct Serving<M> {
    /// The machine, which every call is asked of.
    pub(crate) machine: Arc<M>,
    /// The token a call is let in by.
    pub(crate) token: Token,
    /// The mode every answer states.
    pub(crate) mode: Mode,
    /// The bounds of a call.
    pub(crate) bounds: Bounds,
}

/// A call whose head was taken.
enum Admitted {
    /// A call on health.
    Health,
    /// A call on the space the machine serves, by the principal it states.
    Call {
        /// The call.
        call: Call,
        /// The principal it states.
        principal: Text,
    },
}

impl<M: Speak> Serving<M> {
    /// Returns the answer to `request`.
    ///
    /// # Errors
    ///
    /// [`Cut`] where its body does not come whole within its time, or its caller leaves: its
    /// connection is then closed with no answer.
    pub(crate) async fn answer(&self, request: Request<Incoming>) -> Result<Response<String>, Cut> {
        let (head, body) = request.into_parts();
        let answered = match self.admitted(&head) {
            Ok(Admitted::Health) => {
                body::read_off(&head, body, &self.bounds).await?;
                return Ok(answer::healthy(self.mode));
            }
            Ok(Admitted::Call { call, principal }) => {
                match body::whole(&head, body, &self.bounds).await? {
                    Ok(bytes) => self.called(call, &principal, &bytes).await,
                    Err(refused) => Err(refused),
                }
            }
            Err(refused) => {
                body::read_off(&head, body, &self.bounds).await?;
                Err(refused)
            }
        };
        Ok(match answered {
            Ok(shape) => answer::shaped(self.mode, shape),
            Err(refused) => answer::refused(self.mode, refused),
        })
    }

    /// Takes the head `head`: its host, health, its token, its route and method, its principal
    /// and its space, in that order.
    fn admitted(&self, head: &Parts) -> Result<Admitted, Refused> {
        if !caller::names_us(head) {
            return Err(Refused::ForeignHost);
        }
        let path = head.uri.path();
        let route = route::route(path);
        if route == Some(Route::Health) && head.method == Method::GET {
            return Ok(Admitted::Health);
        }
        if !self.token.lets_in(&head.headers) {
            return Err(Refused::Unauthenticated);
        }
        let Some(route) = route else {
            return Err(Refused::UnknownRoute(path.to_owned()));
        };
        if head.method != route.method() {
            return Err(Refused::WrongMethod {
                method: head.method.as_str().to_owned(),
                allowed: route.allowed(),
            });
        }
        let (space, call) = match route {
            Route::Health => return Ok(Admitted::Health),
            Route::Call { space, call } => (space, call),
        };
        let principal = caller::principal(&head.headers).map_err(Refused::Malformed)?;
        let served = (route::decoded(space))
            .and_then(|name| Text::new(&name).ok())
            .is_some_and(|name| self.machine.serves_named(&name));
        if !served {
            return Err(Refused::UnknownSpace(space.to_owned()));
        }
        Ok(Admitted::Call { call, principal })
    }

    /// Returns what the machine answers `call` by `principal`, whose body is `bytes`, written as
    /// the wire writes it.
    async fn called(&self, call: Call, principal: &Text, bytes: &[u8]) -> Result<String, Refused> {
        match call {
            Call::Act => {
                let act: Act = shaped(serde_json::from_slice(bytes))?;
                match self.machine.act(principal, &act).await? {
                    Acted::Receipt(receipt) => written(serde_json::to_string(&receipt)),
                    Acted::Refused { refusal, rule } => Err(Refused::Plane {
                        refusal: Box::new(refusal),
                        rule,
                    }),
                }
            }
            Call::Signal => {
                let signal: Signal = shaped(serde_json::from_slice(bytes))?;
                match self.machine.heard(principal, &signal).await? {
                    Heard::Kept(signalled) => written(serde_json::to_string(&signalled)),
                    Heard::Refused { refusal, rule } => Err(Refused::Plane {
                        refusal: Box::new(refusal),
                        rule,
                    }),
                }
            }
            Call::Read => {
                let read: Read = shaped(serde_json::from_slice(bytes))?;
                written(serde_json::to_string(
                    &self.machine.viewed(principal, &read).await?,
                ))
            }
            Call::Wait => Err(Refused::NotBuilt(
                "a wait, the held read of `waits`, is not served by this version of the server; \
                 nothing was read or changed"
                    .to_owned(),
            )),
        }
    }
}

/// Returns a body as the wire's reader `read` it into a shape.
///
/// # Errors
///
/// `malformed`, with what the reader said, where the body is not JSON or not the shape.
fn shaped<T>(read: serde_json::Result<T>) -> Result<T, Refused> {
    read.map_err(|said| Refused::Malformed(said.to_string()))
}

/// Returns a shape as the JSON library `wrote` it, as the wire writes it.
///
/// # Errors
///
/// A fault, where it could not be written.
fn written(wrote: serde_json::Result<String>) -> Result<String, Refused> {
    wrote.map_err(|_| Refused::Fault)
}

/// Returns the answer to `request` that `serving` gives, for hyper.
///
/// # Errors
///
/// As [`Serving::answer`].
pub(crate) async fn answered<M: Speak>(
    serving: Arc<Serving<M>>,
    request: Request<Incoming>,
) -> Result<Response<String>, Cut> {
    serving.answer(request).await
}
