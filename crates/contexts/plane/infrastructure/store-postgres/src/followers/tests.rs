// SPDX-License-Identifier: Apache-2.0
//! The feed's statement held to its plan on a real Postgres, over a store of 100,000 entries in
//! 100 spaces, its statistics taken.

use tokio_postgres::types::{ToSql, Type};

use super::FEED;
use crate::courier::tests::{Node, dropped, loaded, nodes, planned, read, reads};
use crate::scratch::{connected, made, named, quoted, runtime};

/// The feed reads a page of entries by the entries' primary key and each one's content by one
/// probe of the content's, and never a space's entries or content whole.
///
/// Scenario: a store on a real Postgres holding 100,000 entries, each with its content, in 100
/// spaces, its statistics taken; the server's plan of the feed of the space `s10` after the
/// cursor at generation 1 and revision 510, at most 100 entries.
///
/// Expected behavior:
/// - no node of the plan is a scan of a whole table of the ledger;
/// - it reads `entry` by its primary key three times, twice a probe of the cursor's entry, where
///   the server reads whether it names one and again for the page, and once for the page, and
///   `content` by its primary key, a probe for each entry of the page, and nothing else;
/// - each probe of the cursor is on the space and its revision, and the page's search on the space
///   and the revisions after it.
#[test]
fn the_feed_reads_a_page_by_the_entries_key_and_each_content_by_one_probe() {
    runtime().block_on(async {
        let client = connected().await;
        let name = named("feed_plans", 0);
        let _place = made(&client, &name).await;
        let schema = quoted(&name);
        loaded(&client, &schema).await;
        let (space, generation, revision, limit) = (b"s10".to_vec(), 1_i64, 510_i64, 100_i64);
        let values: [(&(dyn ToSql + Sync), Type); 4] = [
            (&space, Type::BYTEA),
            (&generation, Type::INT8),
            (&revision, Type::INT8),
            (&limit, Type::INT8),
        ];

        let feed = nodes(&planned(&client, &schema, FEED, &values).await);
        dropped(&client, &schema).await;

        let whole: Vec<&Node> = feed.iter().filter(|node| node.kind == "Seq Scan").collect();
        assert_eq!(whole, Vec::<&Node>::new());
        assert_eq!(
            reads(&feed),
            [
                read("Index Scan", "entry", "entry_pkey"),
                read("Index Scan", "entry", "entry_pkey"),
                read("Index Scan", "entry", "entry_pkey"),
                read("Index Scan", "content", "content_pkey")
            ]
        );
        let searched: Vec<&str> = feed
            .iter()
            .filter(|node| node.index == "entry_pkey")
            .map(|node| node.condition.as_str())
            .collect();
        let probe = "((space = '\\x733130'::bytea) AND (revision = '510'::bigint))";
        assert_eq!(
            searched,
            [
                probe,
                probe,
                "((space = '\\x733130'::bytea) AND (revision > '510'::bigint))"
            ]
        );
    });
}
