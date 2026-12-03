// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::rules` that an entry or a fact of a spelled kind holds.

use kernel::shape::rules;

cases!(rules::Scope { Installation(first), Space(first), Compartment(first), Enactment(first) });
fields!(rules::Epoch { scope, number });
one!(rules::Installation);
fields!(rules::Compartment { space, name });
fields!(rules::Enactment {
    space,
    protocol,
    key
});
