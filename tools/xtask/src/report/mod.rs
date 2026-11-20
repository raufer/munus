// SPDX-License-Identifier: Apache-2.0
//! What a run reports: its findings, failed tools and notes as it prints them
//! ([`render`]), and the tests' `JUnit` reports that it reads back
//! ([`junit`]).

pub mod junit;
pub mod render;
