// SPDX-License-Identifier: Apache-2.0
//! The due list's statements held to their plans on a real Postgres: what is due in every space,
//! the read by due time, and a keep's move of a due time, each planned by the server over a
//! store of 100,000 facts and entries in 100 spaces, vacuumed and its statistics taken; and what
//! is due in every space again, run, over 20,000 facts due at one time and never vacuumed, where a
//! read must cost its limit and not the facts that share its time.
//!
//! A statement that stops using its index is seen by no test of behaviour, so its plan is held:
//! the relation and the index each step reads, and that none reads a large table whole. A plan is
//! read in the server's YAML form, one node a `Node Type` line and its fields after it.

use tokio_postgres::Client;
use tokio_postgres::types::{ToSql, Type};

use super::{DUE, DUE_AFTER};
use crate::beside::KEEP;
use crate::ledger::{BY_DUE, reading};
use crate::migration::written;
use crate::scratch::{connected, made, named, quoted, runtime};

/// Holds one node of a plan: its type, the relation and the index it reads, its index's condition
/// and its filter, each as the server writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Node {
    /// Its type, such as `Index Scan`.
    pub(crate) kind: String,
    /// The relation it reads, where it reads one.
    pub(crate) relation: String,
    /// The index it reads, where it reads one.
    pub(crate) index: String,
    /// Its index's condition, where it has one.
    pub(crate) condition: String,
    /// What it holds each row it reads to besides its index's condition, where it holds any.
    pub(crate) filter: String,
    /// The rows it gave, where the plan was run.
    pub(crate) rows: String,
}

/// Returns a field's value in a line of a plan in YAML, its quotes taken off and its escaped
/// backslashes read.
fn valued(line: &str, field: &str) -> Option<String> {
    let value = line
        .trim_start()
        .trim_start_matches("- ")
        .strip_prefix(field)?;
    Some(value.trim().trim_matches('"').replace("\\\\", "\\"))
}

/// Returns the nodes of a plan in the server's YAML form, in its order.
pub(crate) fn nodes(plan: &str) -> Vec<Node> {
    let mut nodes: Vec<Node> = Vec::new();
    for line in plan.lines() {
        if let Some(kind) = valued(line, "Node Type:") {
            nodes.push(Node {
                kind,
                ..Node::default()
            });
        }
        let Some(node) = nodes.last_mut() else {
            continue;
        };
        if let Some(relation) = valued(line, "Relation Name:") {
            node.relation = relation;
        }
        if let Some(index) = valued(line, "Index Name:") {
            node.index = index;
        }
        if let Some(condition) = valued(line, "Index Cond:") {
            node.condition = condition;
        }
        if let Some(filter) = valued(line, "Filter:") {
            node.filter = filter;
        }
        if let Some(rows) = valued(line, "Actual Rows:") {
            node.rows = rows;
        }
    }
    nodes
}

/// Returns the server's plan of a statement of the store, written for the schema given, with its
/// values, in YAML.
pub(crate) async fn planned(
    client: &Client,
    schema: &str,
    template: &str,
    values: &[(&(dyn ToSql + Sync), Type)],
) -> String {
    explained(
        client,
        "EXPLAIN (FORMAT YAML)",
        &written(template, schema),
        values,
    )
    .await
}

/// Returns what `explain` answers of a statement's text with its values, in one string.
async fn explained(
    client: &Client,
    explain: &str,
    text: &str,
    values: &[(&(dyn ToSql + Sync), Type)],
) -> String {
    let rows = client
        .query_typed(&format!("{explain} {text}"), values)
        .await
        .unwrap();
    rows.iter().map(|row| row.get::<_, String>(0)).collect()
}

/// Returns the nodes of a plan that read a relation, each as its type, relation and index.
pub(crate) fn reads(nodes: &[Node]) -> Vec<(String, String, String)> {
    nodes
        .iter()
        .filter(|node| !node.relation.is_empty() || !node.index.is_empty())
        .map(|node| (node.kind.clone(), node.relation.clone(), node.index.clone()))
        .collect()
}

/// Returns an owned plan's read, its type, relation and index.
pub(crate) fn read(kind: &str, relation: &str, index: &str) -> (String, String, String) {
    (kind.to_owned(), relation.to_owned(), index.to_owned())
}

/// Loads a store's schema with 100,000 entries and as many facts in 100 spaces, every tenth fact
/// due at its revision, and vacuums each table the plans read and takes its statistics. A scan of
/// an index alone is cheaper once a vacuum has marked the table's pages, so a plan read before the
/// server's own vacuum comes would turn on whether it has come yet.
pub(crate) async fn loaded(client: &Client, schema: &str) {
    for statement in [
        "INSERT INTO {s}.entry (space, revision, generation, time, author, id, written)
         SELECT convert_to('s' || (n % 100), 'UTF8'), n, 1, n, '\\x00'::bytea,
             convert_to('e' || n, 'UTF8'), '\\x00'::bytea FROM generate_series(1, 100000) AS n",
        "INSERT INTO {s}.content (space, revision, content)
         SELECT convert_to('s' || (n % 100), 'UTF8'), n, '\\x00'::bytea
         FROM generate_series(1, 100000) AS n",
        "INSERT INTO {s}.fact (space, id, written, revision, due)
         SELECT convert_to('s' || (n % 100), 'UTF8'), convert_to('f' || n, 'UTF8'),
             '\\x00'::bytea, n, CASE WHEN n % 10 = 0 THEN n END
         FROM generate_series(1, 100000) AS n",
        "VACUUM (ANALYZE) {s}.entry, {s}.content, {s}.fact",
    ] {
        client
            .query_typed(&written(statement, schema), &[])
            .await
            .unwrap();
    }
}

/// Returns the server's plans, each as its nodes, of what is due in every space by the time 50,000,
/// at most 100, from the start and after the item `f110` of `s10` at 110; of the read by due time
/// of the space `s10` by that time; and of a keep of a heartbeat about the fact `f110` that moves
/// its due time to 7, decided at generation 1 and revision 900.
async fn plans(client: &Client, schema: &str) -> [Vec<Node>; 4] {
    let (by, limit, space, about) = (50_000_i64, 100_i64, b"s10".to_vec(), b"f110".to_vec());
    let (signal, value, at, due) = (b"beat".to_vec(), b"v".to_vec(), 1_i64, Some(7_i64));
    let (generation, revision) = (1_i64, 900_i64);
    let due_list = [
        (&by as &(dyn ToSql + Sync), Type::INT8),
        (&limit, Type::INT8),
    ];
    let after = 110_i64;
    let due_after = [
        (&by as &(dyn ToSql + Sync), Type::INT8),
        (&limit, Type::INT8),
        (&after, Type::INT8),
        (&space, Type::BYTEA),
        (&about, Type::BYTEA),
    ];
    let by_due = [
        (&space as &(dyn ToSql + Sync), Type::BYTEA),
        (&by, Type::INT8),
    ];
    // jscpd:ignore-start: the plan of a keep binds the keep's own values, in the keep's own order
    let keep: [(&(dyn ToSql + Sync), Type); 8] = [
        (&space, Type::BYTEA),
        (&signal, Type::BYTEA),
        (&about, Type::BYTEA),
        (&at, Type::INT8),
        (&value, Type::BYTEA),
        (&due, Type::INT8),
        (&generation, Type::INT8),
        (&revision, Type::INT8),
    ];
    // jscpd:ignore-end
    [
        nodes(&planned(client, schema, DUE, &due_list).await),
        nodes(&planned(client, schema, DUE_AFTER, &due_after).await),
        nodes(&planned(client, schema, &reading(BY_DUE), &by_due).await),
        nodes(&planned(client, schema, KEEP, &keep).await),
    ]
}

/// Drops a plan test's schema and its 100,000 rows of each table once the plans are read, so that
/// a database the tests are given does not fill with them.
pub(crate) async fn dropped(client: &Client, schema: &str) {
    client
        .query_typed(&format!("DROP SCHEMA {schema} CASCADE"), &[])
        .await
        .unwrap();
}

/// Holds the plans of what is due in every space, from the start and after an item: each a scan
/// of `fact` by `fact_due_list` alone under its limit, which sorts nothing, its condition on the
/// due time, and where it reads on on the item's row value too, with no filter.
fn listed(due_list: &[Node], due_after: &[Node]) {
    let kinds =
        |plan: &[Node]| -> Vec<String> { plan.iter().map(|node| node.kind.clone()).collect() };
    let condition = |plan: &[Node]| -> (String, String) {
        (plan.iter().find(|node| node.index == "fact_due_list")).map_or_else(
            || (String::new(), String::new()),
            |node| (node.condition.clone(), node.filter.clone()),
        )
    };
    let searched = ["Limit", "Index Only Scan"];
    assert_eq!(
        (kinds(due_list), kinds(due_after)),
        (
            searched.map(String::from).to_vec(),
            searched.map(String::from).to_vec()
        )
    );
    assert_eq!(
        (reads(due_list), reads(due_after)),
        (
            vec![read("Index Only Scan", "fact", "fact_due_list")],
            vec![read("Index Only Scan", "fact", "fact_due_list")]
        )
    );
    assert_eq!(
        condition(due_list),
        ("(due <= '50000'::bigint)".to_owned(), String::new())
    );
    assert_eq!(
        condition(due_after),
        (
            "((due <= '50000'::bigint) AND (ROW(due, space, id) > ROW('110'::bigint, \
             '\\x733130'::bytea, '\\x66313130'::bytea)))"
                .to_owned(),
            String::new()
        )
    );
}

/// Every statement of the due list is a search by the index it is written for, and none reads a
/// table of the ledger whole.
///
/// Scenario: a store on a real Postgres holding 100,000 facts and entries in 100 spaces, every
/// tenth fact due, vacuumed and its statistics taken; the server's plan of what is due in every space by the
/// time 50,000, at most 100, from the start and after the item `f110` of `s10` at 110; of the read
/// by due time of the space `s10`; and of a keep of a signal about the fact `f110` that moves its
/// due time, decided at generation 1 and revision 900.
///
/// Expected behavior:
/// - no node of any plan is a scan of a whole table of the ledger;
/// - what is due in every space is one scan of `fact` by `fact_due_list` alone, under its limit,
///   which sorts nothing, its condition on the due time and no filter; after an item, the same,
///   its condition on the due time and on the item's row value of due time, space and id, and no
///   filter;
/// - the read by due time reads `fact` by `fact_space_due` alone, its condition on the space and
///   the due time;
/// - the keep's move updates `fact` once the entry it was decided at is found, by `entry`'s
///   primary key on the space and that revision; it finds the fact by its primary key on the space
///   and the id, and the fact's last move by `entry`'s primary key on the space and the fact's
///   revision, and reads nothing else of the ledger.
#[test]
fn every_statement_of_the_due_list_is_a_search_by_the_index_it_is_written_for() {
    runtime().block_on(async {
        let client = connected().await;
        let name = named("due_plans", 0);
        let _place = made(&client, &name).await;
        let schema = quoted(&name);
        loaded(&client, &schema).await;
        let [due_list, due_after, by_due, moved] = plans(&client, &schema).await;
        dropped(&client, &schema).await;

        let whole: Vec<&Node> = [&due_list, &due_after, &by_due, &moved]
            .into_iter()
            .flatten()
            .filter(|node| {
                node.kind == "Seq Scan"
                    && ["fact", "entry", "content"].contains(&node.relation.as_str())
            })
            .collect();
        assert_eq!(whole, Vec::<&Node>::new());
        listed(&due_list, &due_after);
        let by_due_fact: Vec<(String, String, String)> = reads(&by_due)
            .into_iter()
            .filter(|(_, relation, index)| relation == "fact" || index.starts_with("fact"))
            .collect();
        assert_eq!(
            by_due_fact,
            [
                read("Bitmap Heap Scan", "fact", ""),
                read("Bitmap Index Scan", "", "fact_space_due")
            ]
        );
        let space_due = by_due.iter().find(|node| node.index == "fact_space_due");
        assert_eq!(
            space_due.map(|node| node.condition.as_str()),
            Some("((space = '\\x733130'::bytea) AND (due <= '50000'::bigint))")
        );
        let moving: Vec<(String, String, String)> = reads(&moved)
            .into_iter()
            .filter(|(_, relation, _)| relation != "signal")
            .collect();
        assert_eq!(
            moving,
            [
                read("ModifyTable", "fact", ""),
                read("Index Scan", "entry", "entry_pkey"),
                read("Index Scan", "fact", "fact_pkey"),
                read("Index Scan", "entry", "entry_pkey")
            ]
        );
        let searched: Vec<&str> = moved
            .iter()
            .filter(|node| node.kind == "Index Scan")
            .map(|node| node.condition.as_str())
            .collect();
        assert_eq!(
            searched,
            [
                "((space = '\\x733130'::bytea) AND (revision = '900'::bigint))",
                "((space = '\\x733130'::bytea) AND (id = '\\x66313130'::bytea))",
                "((space = '\\x733130'::bytea) AND (revision = fact.revision))"
            ]
        );
    });
}

/// Loads a store's schema with 20,000 facts due at 500 in 100 spaces, and 1,000 facts after them,
/// each due at its own time from 20,001 to 21,000, and takes the statistics of `fact`.
async fn tied(client: &Client, schema: &str) {
    for statement in [
        "INSERT INTO {s}.fact (space, id, written, revision, due)
         SELECT convert_to('s' || (n % 100), 'UTF8'), convert_to('t' || n, 'UTF8'),
             '\\x00'::bytea, n, CASE WHEN n <= 20000 THEN 500 ELSE n END
         FROM generate_series(1, 21000) AS n",
        "ANALYZE {s}.fact",
    ] {
        client
            .query_typed(&written(statement, schema), &[])
            .await
            .unwrap();
    }
}

/// What is due in every space reads only its limit's items at a time that 20,000 facts share,
/// from the start and after an item among them: each one search of `fact_due_list`, the index in
/// the list's whole order, which reads the index alone and sorts nothing.
///
/// Scenario: a store on a real Postgres holding 20,000 facts due at 500 in 100 spaces and 1,000
/// due after them, its statistics taken and never vacuumed; what is due in every space by the time 30,000, at most
/// 100, from the start and after the item `t1` of `s1` at 500, each run by the server and its plan
/// read. A plan by `fact_due`, the index on the due time alone, reads every fact due at 500 to
/// give the first 100 in the list's order.
///
/// Expected behavior:
/// - each is a scan of `fact` by `fact_due_list` alone under its limit, which gives 100 rows;
/// - its condition is on the due time, and after the item on the item's row value too, with no
///   filter.
#[test]
fn what_is_due_reads_only_its_limit_at_a_time_twenty_thousand_facts_share() {
    runtime().block_on(async {
        let client = connected().await;
        let name = named("due_tied", 0);
        let _place = made(&client, &name).await;
        let schema = quoted(&name);
        tied(&client, &schema).await;
        let (by, limit, at, space, about) =
            (30_000_i64, 100_i64, 500_i64, b"s1".to_vec(), b"t1".to_vec());
        let run = "EXPLAIN (ANALYZE, TIMING OFF, FORMAT YAML)";
        let from_start = [
            (&by as &(dyn ToSql + Sync), Type::INT8),
            (&limit, Type::INT8),
        ];
        let after = [
            (&by as &(dyn ToSql + Sync), Type::INT8),
            (&limit, Type::INT8),
            (&at, Type::INT8),
            (&space, Type::BYTEA),
            (&about, Type::BYTEA),
        ];
        let plans = [
            nodes(&explained(&client, run, &written(DUE, &schema), &from_start).await),
            nodes(&explained(&client, run, &written(DUE_AFTER, &schema), &after).await),
        ];
        dropped(&client, &schema).await;

        let searched = |plan: &[Node]| -> Vec<(String, String, String, String, String)> {
            plan.iter()
                .map(|node| {
                    (
                        node.kind.clone(),
                        node.index.clone(),
                        node.rows.clone(),
                        node.condition.clone(),
                        node.filter.clone(),
                    )
                })
                .collect()
        };
        let node = |kind: &str, index: &str, condition: &str| {
            (
                kind.to_owned(),
                index.to_owned(),
                "100".to_owned(),
                condition.to_owned(),
                String::new(),
            )
        };
        assert_eq!(
            plans.each_ref().map(|plan| searched(plan)),
            [
                vec![
                    node("Limit", "", ""),
                    node(
                        "Index Only Scan",
                        "fact_due_list",
                        "(due <= '30000'::bigint)"
                    ),
                ],
                vec![
                    node("Limit", "", ""),
                    node(
                        "Index Only Scan",
                        "fact_due_list",
                        "((due <= '30000'::bigint) AND (ROW(due, space, id) > ROW('500'::bigint, \
                         '\\x7331'::bytea, '\\x7431'::bytea)))"
                    ),
                ],
            ]
        );
    });
}
