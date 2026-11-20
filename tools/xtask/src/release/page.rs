// SPDX-License-Identifier: Apache-2.0
//! The release page says in which order the publishing jobs run, and the
//! stage holds that it names them as the workflow chains them
//! ([`super::publishing::CHAIN`]).

use crate::finding::Finding;
use crate::release::LINT;
use crate::release::publishing::CHAIN;

/// The release page, from the root.
pub const PAGE: &str = "docs/release.md";

/// Where the page names the publishing jobs, in order.
const PAGE_ORDER: &str = "The publishing jobs run in this order, each after the one before: ";

/// The finding of a release page that does not name the publishing jobs in
/// the order the workflow runs them, [`CHAIN`].
#[must_use]
pub fn page_order(page: &str) -> Vec<Finding> {
    let found = page.lines().enumerate().find_map(|(index, line)| {
        line.split_once(PAGE_ORDER).map(|(_, rest)| {
            let named: Vec<&str> = rest
                .split('`')
                .skip(1)
                .step_by(2)
                .take(CHAIN.len())
                .collect();
            (index, named)
        })
    });
    let wanted = format!("`{}`", CHAIN.join("`, `"));
    match found {
        Some((_, named)) if named == CHAIN => Vec::new(),
        Some((index, named)) => vec![Finding::new(
            LINT,
            PAGE,
            u32::try_from(index + 1).unwrap_or(u32::MAX),
            &format!(
                "The page names the publishing jobs in the order `{}`, and the workflow runs them {wanted}",
                named.join("`, `")
            ),
            &format!("Name them as the workflow runs them: {wanted}."),
        )],
        None => vec![Finding::new(
            LINT,
            PAGE,
            1,
            "The page does not say in which order the publishing jobs run",
            &format!("Say it in one sentence: `{PAGE_ORDER}{wanted}.`"),
        )],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_page_names_the_publishing_jobs_in_the_workflow_s_order() {
        let right = "x\nThe publishing jobs run in this order, each after the one before: `publish-npm`, `publish-crates`, `publish-pypi`, `publish-github`. More.\n";

        assert_eq!(super::page_order(right), Vec::new());
        let swapped = super::page_order(&right.replace(
            "`publish-crates`, `publish-pypi`",
            "`publish-pypi`, `publish-crates`",
        ));
        assert_eq!(swapped.len(), 1);
        assert_eq!(swapped[0].line, 2);
        assert!(swapped[0].message.contains("and the workflow runs them"));
        assert!(
            super::page_order("nothing\n")[0]
                .message
                .contains("does not say")
        );
    }
}
