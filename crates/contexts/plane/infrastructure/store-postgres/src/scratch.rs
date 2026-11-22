// SPDX-License-Identifier: Apache-2.0
//! What the crate's own tests that reach a server share: the database `MUNUS_TEST_POSTGRES_URL`
//! names, a runtime, a connection of the tests' own, and a schema of a test's own that holds a new
//! store. These tests hold what a plan, a server and a process do, so they are not tests with no
//! input or output; the plans of the due list and of the feed, and the kill harness, are among
//! them.

use tokio::runtime::Runtime;
use tokio_postgres::{Client, NoTls};

use crate::Schema;

/// The variable that names the database the tests make their schemas in.
pub(crate) const VARIABLE: &str = "MUNUS_TEST_POSTGRES_URL";

/// Returns the address of the database the tests make their schemas in, or fails the test in
/// words that say what to set or install.
pub(crate) fn url() -> String {
    std::env::var(VARIABLE).unwrap_or_else(|_| {
        panic!(
            "the store's tests found no Postgres: `{VARIABLE}` is unset. Set it to the address of \
             a database the tests may make schemas in, or install Docker and run `cargo xtask \
             verify`, which starts one"
        )
    })
}

/// Returns a runtime of one thread, with its input and its time, for one test.
pub(crate) fn runtime() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns the tests' own connection to the database, its task on the runtime the caller runs on.
pub(crate) async fn connected() -> Client {
    let (client, connection) = tokio_postgres::connect(&url(), NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

/// Returns a schema's name as an identifier in a statement's text.
pub(crate) fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Returns the name of a test's schema: its word, the process and a count, so that tests at once
/// never meet.
pub(crate) fn named(word: &str, count: u64) -> String {
    format!("munus_unit_{word}_{}_{count}", std::process::id())
}

/// Makes a new store in a schema of its own named as given, on the tests' connection, dropping
/// one that a run before left there.
pub(crate) async fn made(client: &Client, name: &str) -> Schema {
    let schema = quoted(name);
    for statement in [
        format!("DROP SCHEMA IF EXISTS {schema} CASCADE"),
        format!("CREATE SCHEMA {schema}"),
    ] {
        client.query_typed(&statement, &[]).await.unwrap();
    }
    Schema::new(&url(), name).await.unwrap()
}
