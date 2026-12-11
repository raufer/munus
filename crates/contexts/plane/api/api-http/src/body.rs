// SPDX-License-Identifier: Apache-2.0
//! A call's body, read whole within its bounds: no more bytes than `Bounds::body`, and in no more
//! time than `Bounds::body_time` from its head.
//!
//! A body that declares more than the bound is refused before a byte of it is read. One that
//! sends more is read on, its bytes past the bound thrown away, to twice the bound, so that the
//! caller has sent what it meant to before it is refused and reads the refusal; then it is
//! refused. A body that does not come whole in its time, or whose caller leaves, is cut off: its
//! connection is closed with no answer.

use std::fmt;
use std::future::poll_fn;
use std::pin::pin;

use hyper::body::{Body as _, Incoming};
use hyper::header::CONTENT_LENGTH;
use hyper::http::request::Parts;

use crate::bounds::Bounds;
use crate::refused::Refused;

/// A call cut off with no answer: its body did not come whole in its time, or its caller left.
#[derive(Debug)]
pub(crate) struct Cut;

impl fmt::Display for Cut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the call's body did not come whole in its time")
    }
}

impl std::error::Error for Cut {}

/// Returns the bytes of the body `body` of the call whose head is `head`, read within `bounds`;
/// or its refusal `too_large`.
///
/// # Errors
///
/// [`Cut`] where the body does not come whole within `Bounds::body_time`, or its caller leaves.
pub(crate) async fn whole(
    head: &Parts,
    body: Incoming,
    bounds: &Bounds,
) -> Result<Result<Vec<u8>, Refused>, Cut> {
    let declared = (head.headers.get(CONTENT_LENGTH))
        .and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|length| length > u64::try_from(bounds.body).unwrap_or(u64::MAX)) {
        return Ok(Err(Refused::TooLarge(bounds.body)));
    }
    tokio::time::timeout(bounds.body_time, read(body, bounds.body))
        .await
        .map_err(|_| Cut)?
}

/// Reads `body` to its end, keeping at most `bound` bytes, and past twice that reads no more.
async fn read(body: Incoming, bound: usize) -> Result<Result<Vec<u8>, Refused>, Cut> {
    let mut body = pin!(body);
    let mut bytes = Vec::new();
    let mut came = 0_usize;
    while let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await {
        let Ok(data) = frame.map_err(|_| Cut)?.into_data() else {
            continue;
        };
        came = came.saturating_add(data.len());
        if came <= bound {
            bytes.extend_from_slice(&data);
        } else if came > bound.saturating_mul(2) {
            break;
        }
    }
    Ok(if came > bound {
        Err(Refused::TooLarge(bound))
    } else {
        Ok(bytes)
    })
}
