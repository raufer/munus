// SPDX-License-Identifier: Apache-2.0
//! Reads each section of the map into the types of [`crate::map::table`],
//! and gathers a `[map]` finding for each key that is unknown, missing, or of
//! the wrong kind.

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::finding::Finding;
use crate::map::table::{
    Context, Crate, Holds, Imports, Layer, Listed, Row, Table, Tool, fault, quoted,
};

/// Reads the map's sections and gathers each fault it meets.
pub(super) struct Reader<'t> {
    pub(super) text: &'t str,
    pub(super) faults: Vec<Finding>,
}

type Entry<'i> = (
    &'i Spanned<std::borrow::Cow<'i, str>>,
    &'i Spanned<DeValue<'i>>,
);

impl Reader<'_> {
    fn refuse(&mut self, at: usize, message: &str, fix: &str) {
        self.faults.push(fault(self.text, at, message, fix));
    }

    pub(super) fn table(&mut self, document: &DeTable<'_>) -> (Table, Listed) {
        let mut table = Table::default();
        for (key, value) in document {
            match key.get_ref().as_ref() {
                "rows" | "contexts" | "layers" => {}
                "row" => table.rows = self.sections(value, Self::row),
                "context" => {
                    table.contexts = self.sections(value, Self::context);
                }
                "layer" => table.layers = self.sections(value, Self::layer),
                "crate" => table.crates = self.sections(value, Self::rule),
                "tool" => table.tools = self.sections(value, Self::tool),
                other => self.refuse(
                    key.span().start,
                    &format!("The map has no entry `{other}`."),
                    "Remove it, or spell it as one of `rows`, `contexts`, `layers`, `row`, `context`, `layer`, `crate` and `tool`.",
                ),
            }
        }
        let listed = Listed {
            rows: self.names(document, "rows"),
            contexts: self.names(document, "contexts"),
            layers: self.names(document, "layers"),
        };
        table.rows = ordered(table.rows, &listed.rows, |row| &row.name);
        table.layers = ordered(table.layers, &listed.layers, |layer| &layer.name);
        table.contexts = ordered(table.contexts, &listed.contexts, |context| &context.name);
        (table, listed)
    }

    /// The names a top-level list holds, in order.
    fn names(&mut self, document: &DeTable<'_>, list: &str) -> Vec<String> {
        if let Some(value) = document.get(list) {
            return self.strings(value).unwrap_or_default();
        }
        self.refuse(
            0,
            &format!("The map has no list `{list}`."),
            &format!("Add `{list} = [...]` at the top of the map, in order from the top down."),
        );
        Vec::new()
    }

    /// Reads each entry of a section such as `[row.<name>]`.
    fn sections<T>(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        mut each: impl FnMut(&mut Self, Entry<'_>) -> Option<T>,
    ) -> Vec<T> {
        let DeValue::Table(entries) = value.get_ref() else {
            self.refuse(
                value.span().start,
                "This entry is not a table of named sections.",
                "Write it as `[<section>.<name>]` tables.",
            );
            return Vec::new();
        };
        entries
            .iter()
            .filter_map(|entry| each(self, entry))
            .collect()
    }

    /// The keys of a section, refusing any key outside `known`.
    fn keys<'i>(&mut self, entry: Entry<'i>, known: &[&str]) -> Option<&'i DeTable<'i>> {
        let (name, value) = entry;
        let DeValue::Table(keys) = value.get_ref() else {
            self.refuse(
                name.span().start,
                &format!("`{}` is not a table.", name.get_ref()),
                "Write it as a table of keys.",
            );
            return None;
        };
        for key in keys.keys() {
            if !known.contains(&key.get_ref().as_ref()) {
                self.refuse(
                    key.span().start,
                    &format!("`{}` has no key `{}`.", name.get_ref(), key.get_ref()),
                    &format!("Remove it, or spell it as one of {}.", quoted(known)),
                );
            }
        }
        Some(keys)
    }

    fn row(&mut self, entry: Entry<'_>) -> Option<Row> {
        let keys = self.keys(entry, &["says", "holds", "may_import", "never_imports"])?;
        let says = self.says(entry, keys);
        let holds = match self.text_of(entry, keys, "holds")?.as_str() {
            "crates" => Holds::Crates,
            "itself" => Holds::Itself,
            "contexts" => Holds::Contexts,
            _ => {
                let at = keys.get("holds").map_or(0, |value| value.span().start);
                self.refuse(
                    at,
                    "`holds` is not one of `crates`, `itself` and `contexts`.",
                    "Set `holds` to `crates`, `itself` or `contexts`.",
                );
                return None;
            }
        };
        Some(Row {
            name: entry.0.get_ref().to_string(),
            says,
            holds,
            may_import: self.list_of(entry, keys, "may_import")?,
            never_imports: self.optional_list(keys, "never_imports"),
        })
    }

    fn context(&mut self, entry: Entry<'_>) -> Option<Context> {
        let keys = self.keys(entry, &["says", "may_import"])?;
        let says = self.says(entry, keys);
        let mut may_import = Vec::new();
        for name in self.list_of(entry, keys, "may_import")? {
            if let Some((context, layer)) = name.split_once('.') {
                may_import.push((context.to_owned(), layer.to_owned()));
            } else {
                let at = keys.get("may_import").map_or(0, |value| value.span().start);
                self.refuse(
                    at,
                    &format!("`{name}` names no layer of a context."),
                    "Name another context's layer as `<context>.<layer>`.",
                );
            }
        }
        Some(Context {
            name: entry.0.get_ref().to_string(),
            says,
            may_import,
        })
    }

    fn layer(&mut self, entry: Entry<'_>) -> Option<Layer> {
        let keys = self.keys(
            entry,
            &["says", "may_import", "only_imported_by", "test_suffixes"],
        )?;
        let says = self.says(entry, keys);
        Some(Layer {
            name: entry.0.get_ref().to_string(),
            says,
            may_import: self.list_of(entry, keys, "may_import")?,
            only_imported_by: self.optional_list(keys, "only_imported_by"),
            test_suffixes: self.optional_list(keys, "test_suffixes"),
        })
    }

    fn rule(&mut self, entry: Entry<'_>) -> Option<Crate> {
        let keys = self.keys(entry, &["imports", "tests_of"])?;
        let imports = match keys.get("imports") {
            None => None,
            Some(value) => match text(value).as_deref() {
                Some("nothing") => Some(Imports::Nothing),
                Some("nothing of the workspace") => Some(Imports::NothingOfTheWorkspace),
                _ => {
                    self.refuse(
                        value.span().start,
                        "`imports` is not `nothing` or `nothing of the workspace`.",
                        "Set `imports` to `nothing` or `nothing of the workspace`.",
                    );
                    return None;
                }
            },
        };
        let tests_of = self
            .optional_list(keys, "tests_of")
            .into_iter()
            .map(|place| match place.split_once('.') {
                Some((context, layer)) => (context.to_owned(), Some(layer.to_owned())),
                None => (place, None),
            })
            .collect();
        Some(Crate {
            name: entry.0.get_ref().to_string(),
            imports,
            tests_of,
        })
    }

    fn tool(&mut self, entry: Entry<'_>) -> Option<Tool> {
        let keys = self.keys(entry, &["may_import", "tests_may_import"])?;
        Some(Tool {
            name: entry.0.get_ref().to_string(),
            may_import: self.list_of(entry, keys, "may_import")?,
            tests_may_import: self.optional_list(keys, "tests_may_import"),
        })
    }

    /// Requires `says`, the line a hub's map takes for this entry, and
    /// returns it; empty when it is missing or not a string, which is a fault.
    fn says(&mut self, entry: Entry<'_>, keys: &DeTable<'_>) -> String {
        self.text_of(entry, keys, "says").unwrap_or_default()
    }

    fn text_of(&mut self, entry: Entry<'_>, keys: &DeTable<'_>, key: &str) -> Option<String> {
        let Some(value) = keys.get(key) else {
            self.missing(entry, key, "\"...\"");
            return None;
        };
        let text = text(value);
        if text.is_none() {
            self.refuse(
                value.span().start,
                &format!("`{key}` is not a string."),
                &format!("Write `{key}` as a quoted string."),
            );
        }
        text
    }

    fn list_of(&mut self, entry: Entry<'_>, keys: &DeTable<'_>, key: &str) -> Option<Vec<String>> {
        let Some(value) = keys.get(key) else {
            self.missing(entry, key, "[...]");
            return None;
        };
        self.strings(value)
    }

    fn optional_list(&mut self, keys: &DeTable<'_>, key: &str) -> Vec<String> {
        keys.get(key)
            .and_then(|value| self.strings(value))
            .unwrap_or_default()
    }

    fn missing(&mut self, entry: Entry<'_>, key: &str, shape: &str) {
        self.refuse(
            entry.0.span().start,
            &format!("`{}` has no `{key}`.", entry.0.get_ref()),
            &format!("Add `{key} = {shape}` to `{}`.", entry.0.get_ref()),
        );
    }

    fn strings(&mut self, value: &Spanned<DeValue<'_>>) -> Option<Vec<String>> {
        let found: Option<Vec<String>> = value.get_ref().as_array().and_then(|items| {
            items
                .into_iter()
                .map(|item| item.get_ref().as_str().map(str::to_owned))
                .collect()
        });
        if found.is_none() {
            self.refuse(
                value.span().start,
                "This value is not a list of strings.",
                "Write it as a list of quoted names, such as `[\"utils\"]`.",
            );
        }
        found
    }
}

/// The value as a string, when it is one.
fn text(value: &Spanned<DeValue<'_>>) -> Option<String> {
    value.get_ref().as_str().map(str::to_owned)
}

/// The entries in the order that the top-level list names them; an entry the
/// list does not name, or a name with no entry, is left to the checks.
fn ordered<T>(entries: Vec<T>, order: &[String], name: impl Fn(&T) -> &String) -> Vec<T> {
    let mut entries: Vec<Option<T>> = entries.into_iter().map(Some).collect();
    let mut sorted = Vec::new();
    for wanted in order {
        if let Some(found) = entries
            .iter_mut()
            .find(|entry| entry.as_ref().is_some_and(|entry| name(entry) == wanted))
        {
            sorted.extend(found.take());
        }
    }
    sorted.extend(entries.into_iter().flatten());
    sorted
}
