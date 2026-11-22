// SPDX-License-Identifier: Apache-2.0
//! The cases of the driver's calls that `clippy.toml` disallows, each planted at its line of
//! `cases/planted.txt` in the function `pooled`, after the cases of `lints.rs`.

use super::{Case, case};

/// Every case of the driver's calls, in the order `verify` prints their findings.
pub(super) const CASES: &[Case] = &[
    case(
        "clippy.disallowed_methods",
        "client.prepare(\"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:331: Use of a disallowed method `tokio_postgres::Client::prepare`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.prepare_typed(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:332: Use of a disallowed method `tokio_postgres::Client::prepare_typed`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:333: Use of a disallowed method `tokio_postgres::Client::query`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query_scalar::<i64, _>(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:334: Use of a disallowed method `tokio_postgres::Client::query_scalar`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query_one(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:335: Use of a disallowed method `tokio_postgres::Client::query_one`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query_one_scalar::<i64, _>(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:336: Use of a disallowed method `tokio_postgres::Client::query_one_scalar`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query_opt(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:337: Use of a disallowed method `tokio_postgres::Client::query_opt`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query_opt_scalar::<i64, _>(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:338: Use of a disallowed method `tokio_postgres::Client::query_opt_scalar`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.query_raw(\"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:339: Use of a disallowed method `tokio_postgres::Client::query_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.execute(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:340: Use of a disallowed method `tokio_postgres::Client::execute`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.execute_raw(\"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:341: Use of a disallowed method `tokio_postgres::Client::execute_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.copy_in::<_, &'static [u8]>(\"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:342: Use of a disallowed method `tokio_postgres::Client::copy_in`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "client.copy_out(\"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:343: Use of a disallowed method `tokio_postgres::Client::copy_out`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.prepare(\"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:344: Use of a disallowed method `tokio_postgres::Transaction::prepare`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.prepare_typed(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:345: Use of a disallowed method `tokio_postgres::Transaction::prepare_typed`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.query(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:346: Use of a disallowed method `tokio_postgres::Transaction::query`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.query_one(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:347: Use of a disallowed method `tokio_postgres::Transaction::query_one`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.query_opt(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:348: Use of a disallowed method `tokio_postgres::Transaction::query_opt`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.query_raw(\"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:349: Use of a disallowed method `tokio_postgres::Transaction::query_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.execute(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:350: Use of a disallowed method `tokio_postgres::Transaction::execute`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.execute_raw(\"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:351: Use of a disallowed method `tokio_postgres::Transaction::execute_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.copy_in::<_, &'static [u8]>(\"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:352: Use of a disallowed method `tokio_postgres::Transaction::copy_in`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.copy_out(\"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:353: Use of a disallowed method `tokio_postgres::Transaction::copy_out`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.bind_raw(\"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:354: Use of a disallowed method `tokio_postgres::Transaction::bind_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.bind(\"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:355: Use of a disallowed method `tokio_postgres::Transaction::bind`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.query_portal(&portal, 0)",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:356: Use of a disallowed method `tokio_postgres::Transaction::query_portal`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "transaction.query_portal_raw(&portal, 0)",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:357: Use of a disallowed method `tokio_postgres::Transaction::query_portal_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::prepare(client, \"\")",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:359: Use of a disallowed method `tokio_postgres::GenericClient::prepare`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::prepare_typed(client, \"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:360: Use of a disallowed method `tokio_postgres::GenericClient::prepare_typed`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::query(client, \"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:361: Use of a disallowed method `tokio_postgres::GenericClient::query`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::query_one(client, \"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:362: Use of a disallowed method `tokio_postgres::GenericClient::query_one`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::query_opt(client, \"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:363: Use of a disallowed method `tokio_postgres::GenericClient::query_opt`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::query_raw(client, \"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:364: Use of a disallowed method `tokio_postgres::GenericClient::query_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::execute(client, \"\", &[])",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:365: Use of a disallowed method `tokio_postgres::GenericClient::execute`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "tokio_postgres::GenericClient::execute_raw(client, \"\", std::iter::empty::<i64>())",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:366: Use of a disallowed method `tokio_postgres::GenericClient::execute_raw`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
];
