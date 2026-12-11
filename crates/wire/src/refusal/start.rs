// SPDX-License-Identifier: Apache-2.0
//! The constructors of the refusals that a server's start gives where it does not come to listen:
//! its port, its data directory, its store and the volume the directory is on.
//!
//! Each declares no key: what the start met is the program's note to say, in its own words, and
//! each fix is the one change that clears every case of its reason.

use crate::{Reason, Refusal};

impl Refusal {
    /// Returns the refusal of a start whose server could not listen at the port it names; it
    /// declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::port_taken();
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn port_taken() -> Self {
        Self::new(Reason::PortTaken, &[])
    }

    /// Returns the refusal of a start that cannot serve its data directory as the directory
    /// stands; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::data_unusable().code(), Code::Generic);
    /// ```
    #[must_use]
    pub fn data_unusable() -> Self {
        Self::new(Reason::DataUnusable, &[])
    }

    /// Returns the refusal of a start that could not open the store or the anchor its data
    /// directory keeps, or make its space there; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::store_unopened().code(), Code::Generic);
    /// ```
    #[must_use]
    pub fn store_unopened() -> Self {
        Self::new(Reason::StoreUnopened, &[])
    }

    /// Returns the refusal of a start whose data directory's volume, or this user's quota on it,
    /// has no room left; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::volume_full().code(), Code::Generic);
    /// ```
    #[must_use]
    pub fn volume_full() -> Self {
        Self::new(Reason::VolumeFull, &[])
    }
}
