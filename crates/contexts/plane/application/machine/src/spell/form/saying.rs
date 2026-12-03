// SPDX-License-Identifier: Apache-2.0
//! The form of each type of the kernel's `shape::saying` that an entry or a kept fact holds.

use kernel::shape::saying;

fields!(saying::Message {
    id,
    envelope,
    to,
    thread,
    synopsis,
    content
});
fields!(saying::Synopsis {
    question,
    summary,
    guidance,
    entities
});
