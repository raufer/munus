// SPDX-License-Identifier: Apache-2.0
//! Reads the specification's table of words, and writes the module of the
//! crate that holds it, `src/words.rs`. The example `words` writes that file
//! with it, and the test `words` holds the committed file to it.

use std::path::PathBuf;

/// The heading's title of the section that holds the table of words.
const TITLE: &str = "Words";

/// Returns where the specification lies in the repository, from this crate's folder.
pub fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/spec/kernel.md")
}

/// The table of words: the section that holds it, such as `§12`, and each word with its meaning.
pub struct Table {
    /// The section, as the specification cites one.
    pub section: String,
    /// Each word, without its bold marks, and its meaning as the table writes it, in the table's order.
    pub rows: Vec<(String, String)>,
}

/// Returns the table of words of the specification `text`: the rows of the
/// first table under the heading `## <n>. Words`.
///
/// # Errors
///
/// A sentence that says what is missing: the heading, the table, or a row in
/// the form `| **word** | meaning |`.
pub fn table(text: &str) -> Result<Table, String> {
    let mut lines = text.lines();
    let number = lines
        .by_ref()
        .find_map(|line| {
            line.strip_prefix("## ")
                .and_then(|heading| heading.strip_suffix(&format!(". {TITLE}")))
        })
        .ok_or_else(|| format!("The specification has no heading `## <n>. {TITLE}`."))?;
    let mut rows = Vec::new();
    let body = lines
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .skip(2);
    for line in body {
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
        let [word, meaning] = cells.as_slice() else {
            return Err(format!(
                "A row of the table holds other than two cells: `{line}`."
            ));
        };
        let word = word
            .strip_prefix("**")
            .and_then(|word| word.strip_suffix("**"))
            .ok_or_else(|| format!("A row's word is not in bold: `{line}`."))?;
        rows.push((word.to_owned(), (*meaning).to_owned()));
    }
    if rows.is_empty() {
        return Err(format!("The section `{TITLE}` holds no table of words."));
    }
    Ok(Table {
        section: format!("§{number}"),
        rows,
    })
}

/// Returns the text of `src/words.rs` that holds `table`.
pub fn module(table: &Table) -> String {
    let rows: Vec<String> = table
        .rows
        .iter()
        .map(|(word, meaning)| format!("    ({word:?}, {meaning:?}),\n"))
        .collect();
    // The licence line below is the written module's, not this file's.
    // REUSE-IgnoreStart
    format!(
        "// SPDX-License-Identifier: Apache-2.0\n\
         //! The words of the specification's table of words, each with its one meaning: written from\n\
         //! `docs/spec/kernel.md` by `cargo run -p munus-cli --example words`, and never by hand.\n\
         \n\
         /// The section of the specification that holds the table, and so defines each word.\n\
         pub(crate) const SECTION: &str = {:?};\n\
         \n\
         /// Each word of the table, in its order, with its meaning as the table writes it.\n\
         #[rustfmt::skip]\n\
         pub(crate) const WORDS: &[(&str, &str)] = &[\n{}];\n",
        table.section,
        rows.concat()
    )
    // REUSE-IgnoreEnd
}
