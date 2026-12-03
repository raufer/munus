// SPDX-License-Identifier: Apache-2.0
//! Judges each dependency that a member declares against the map, and gives
//! one breach, under the most particular rule that it breaks:
//!
//! 1. `MAP-004`: a crate that imports nothing has any dependency at all.
//! 2. `MAP-005`: a crate that imports nothing of the workspace has a
//!    dependency on a member.
//! 3. `MAP-002`: a tool imports what the map does not list for it, or what it
//!    lists for the tool's tests alone outside them; or a crate imports a
//!    tool.
//! 4. `MAP-007`: a crate outside a host imports a layer that hosts alone
//!    import, save the one exception in tests.
//! 5. `MAP-003`: a row imports a row that it never imports.
//! 6. `MAP-012`: a crate depends on a fake or a suite outside its tests,
//!    where the same dependency would pass in its tests; or in its tests,
//!    while it has an example or a bench, which Cargo gives the tests'
//!    dependencies too.
//! 7. `MAP-001`: a crate imports what its row or its layer may not.
//!
//! A dependency for tests is judged as a normal one, with two additions: a
//! context's fakes and suites, and the exception of `MAP-007`. A dependency of
//! the build script is judged as a normal one. A fake or a suite is a crate of
//! a layer with `test_suffixes`, named with one of them.
//!
//! A dependency is matched to a member by its folder, and by its package's
//! name where its manifest gives a version and no path: to a crate under
//! `crates/` then, and never to the crate that declares it.

use crate::finding::lints::House;
use crate::map::place::{self, Place};
use crate::map::table::{Imports, Table, joined, quoted};
use crate::map::workspace::{Dependency, Member, Section, word};

/// The id of an import that the row or the layer does not allow.
pub const IMPORTS: House = House::Map001;
/// The id of an import that a row never makes, such as a client of a context.
pub const NEVER: House = House::Map003;
/// The id of a dependency of a crate that has none at all.
pub const NOTHING: House = House::Map004;
/// The id of a dependency on the workspace of a crate that has none there.
pub const NOTHING_OF_THE_WORKSPACE: House = House::Map005;
/// The id of an import of a layer that hosts alone import.
pub const HOSTS_ALONE: House = House::Map007;
/// The id of a dependency on a fake or a suite outside a crate's tests.
pub const TESTS_ALONE: House = House::Map012;

/// Holds a member and where the map puts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed<'w> {
    /// The member.
    pub member: &'w Member,
    /// Its place.
    pub place: Place,
}

/// Holds one broken rule: its id, what happened and what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breach {
    /// The rule's id.
    pub lint: House,
    /// What happened.
    pub message: String,
    /// What to do.
    pub fix: String,
}

/// Returns the rule that `dependency` of `from` breaks, if any. `placed`
/// holds every member that has a place; a dependency on a member with none
/// is left to that member's own finding.
#[must_use]
pub fn judge(
    table: &Table,
    placed: &[Placed<'_>],
    from: &Placed<'_>,
    dependency: &Dependency,
) -> Option<Breach> {
    let a = &from.member.word;
    let verb = verb(dependency.section);
    let imports = table.rule(a).and_then(|rule| rule.imports);
    if imports == Some(Imports::Nothing) {
        return Some(Breach {
            lint: NOTHING,
            message: format!(
                "`{a}` {verb} `{}`, and `{a}` has no dependency at all, third-party crates included, in its tests either.",
                word(&dependency.name)
            ),
            fix: format!(
                "Remove `{}` from `[{}]`, and write what `{a}` needs inside it.",
                dependency.key,
                dependency.section.table()
            ),
        });
    }
    let to = target(placed, from, dependency)?;
    let b = &to.member.word;
    if imports == Some(Imports::NothingOfTheWorkspace) {
        return Some(Breach {
            lint: NOTHING_OF_THE_WORKSPACE,
            message: format!(
                "`{a}` {verb} `{b}`, a crate of the workspace, and `{a}` imports nothing of the workspace, `utils` included."
            ),
            fix: format!(
                "Remove the dependency, and write what `{a}` needs from `{b}` inside `{a}`."
            ),
        });
    }
    for verdict in [
        tools(table, from, to, dependency.section),
        hosts_alone(table, from, to, dependency),
    ] {
        match verdict {
            Verdict::Silent => {}
            Verdict::Holds => return None,
            Verdict::Breaks(breach) => return Some(breach),
        }
    }
    if let Some(breach) = never(table, from, to, verb) {
        return Some(breach);
    }
    if dependency.section != Section::Tests
        && test_crate(table, to)
        && allowed(table, from, to, Section::Tests)
    {
        return Some(Breach {
            lint: TESTS_ALONE,
            message: format!(
                "`{a}` {verb} `{b}`, a fake or a suite by its name, and a fake or a suite is only ever a test's dependency."
            ),
            fix: format!(
                "Move `{}` from `[{}]` to `[dev-dependencies]`.",
                dependency.key,
                dependency.section.table()
            ),
        });
    }
    if let Some(breach) = example_beside(table, from, to, dependency) {
        return Some(breach);
    }
    (!allowed(table, from, to, dependency.section)).then(|| refused(table, from, to, dependency))
}

/// The member that a dependency names: by its folder when its manifest gives
/// a path, and else by its package's name, so that a crate of the workspace
/// declared by a version is judged as the crate it is. By its name it is only
/// ever a crate under `crates/`, since a tool is never published, and never
/// the crate that declares it, whose own release is another crate.
fn target<'p, 'w>(
    placed: &'p [Placed<'w>],
    from: &Placed<'_>,
    dependency: &Dependency,
) -> Option<&'p Placed<'w>> {
    match &dependency.folder {
        Some(folder) => placed.iter().find(|other| &other.member.folder == folder),
        None => placed.iter().find(|other| {
            other.member.name == dependency.name
                && !matches!(other.place, Place::Tool(_))
                && other.member.folder != from.member.folder
        }),
    }
}

/// `MAP-012` for a fake or a suite that a crate depends on in its tests while
/// it has an example or a bench, which Cargo gives that dependency too.
fn example_beside(
    table: &Table,
    from: &Placed<'_>,
    to: &Placed<'_>,
    dependency: &Dependency,
) -> Option<Breach> {
    if dependency.section != Section::Tests
        || !test_crate(table, to)
        || !allowed(table, from, to, Section::Tests)
    {
        return None;
    }
    let target = from.member.examples_and_benches.first()?;
    let (a, b) = (&from.member.word, &to.member.word);
    Some(Breach {
        lint: TESTS_ALONE,
        message: format!(
            "`{a}` depends in its tests on `{b}`, a fake or a suite by its name, and Cargo gives its {target} that dependency too, while a fake or a suite is only ever a test's dependency."
        ),
        fix: format!(
            "Move the {target} to a crate whose tests do not depend on `{b}`, or remove it."
        ),
    })
}

/// Names what one rule says of a dependency.
enum Verdict {
    /// The rule does not speak of it.
    Silent,
    /// The rule allows it, and no later rule is asked.
    Holds,
    /// The rule refuses it.
    Breaks(Breach),
}

/// How a section's dependency reads in a message.
const fn verb(section: Section) -> &'static str {
    match section {
        Section::Normal => "depends on",
        Section::Tests => "depends in its tests on",
        Section::Build => "depends in its build script on",
    }
}

/// `MAP-002` for an import of a tool, or a tool's import: what its `may_import` lists, and in
/// its tests what its `tests_may_import` lists too.
fn tools(table: &Table, from: &Placed<'_>, to: &Placed<'_>, section: Section) -> Verdict {
    let verb = verb(section);
    let (a, b) = (&from.member.word, &to.member.word);
    if let Place::Tool(_) = to.place {
        return Verdict::Breaks(Breach {
            lint: place::LINT,
            message: format!(
                "`{a}` {verb} `{b}`, the tool in `{}`, and nothing imports a tool.",
                to.member.folder
            ),
            fix: format!(
                "Remove the dependency, and move what both need into a crate that `{a}` may import."
            ),
        });
    }
    let Place::Tool(tool) = &from.place else {
        return Verdict::Silent;
    };
    let (may_import, tests_may_import) = table
        .tools
        .iter()
        .find(|known| &known.name == tool)
        .map_or_else(Default::default, |known| {
            (known.may_import.clone(), known.tests_may_import.clone())
        });
    if may_import.contains(b) || (section == Section::Tests && tests_may_import.contains(b)) {
        return Verdict::Holds;
    }
    let tests = if tests_may_import.is_empty() {
        String::new()
    } else {
        format!(", and in its tests {} too", quoted(&tests_may_import))
    };
    Verdict::Breaks(Breach {
        lint: place::LINT,
        message: format!(
            "The tool `{a}` {verb} `{b}`, and the tool `{a}` {}{tests}.",
            may(&may_import)
        ),
        fix: if tests_may_import.contains(b) {
            format!(
                "Move the dependency to `[dev-dependencies]`: `tests_may_import` of `[tool.{tool}]` in `crates/map.toml` lists `{b}` for the tests of `{a}` alone."
            )
        } else {
            format!(
                "Remove the dependency: `[tool.{tool}]` in `crates/map.toml` lists what `{a}` may import."
            )
        },
    })
}

/// `MAP-007` for an import of a layer that hosts alone import: silent when
/// the layer is free to import or the importer is a host, and holding for
/// the exception in tests.
fn hosts_alone(
    table: &Table,
    from: &Placed<'_>,
    to: &Placed<'_>,
    dependency: &Dependency,
) -> Verdict {
    let Place::Layer { layer, .. } = &to.place else {
        return Verdict::Silent;
    };
    let Some((_, found)) = table.layer(layer) else {
        return Verdict::Silent;
    };
    let only = &found.only_imported_by;
    if only.is_empty()
        || from
            .place
            .row(table)
            .is_some_and(|row| only.iter().any(|host| host == row))
    {
        return Verdict::Silent;
    }
    let (a, b) = (&from.member.word, &to.member.word);
    let tests_of = table
        .rule(b)
        .map_or_else(Vec::new, |rule| rule.tests_of.clone());
    let excepted = dependency.section == Section::Tests && reaches(&from.place, &tests_of);
    if excepted {
        return match from.member.examples_and_benches.first() {
            None => Verdict::Holds,
            Some(target) => Verdict::Breaks(Breach {
                lint: HOSTS_ALONE,
                message: format!(
                    "`{a}` depends in its tests on `{b}`, and Cargo gives its {target} that dependency too, while only tests may reach `{b}`."
                ),
                fix: format!(
                    "Move the {target} to a crate whose tests do not depend on `{b}`, or remove it."
                ),
            }),
        };
    }
    let rows: Vec<String> = only.iter().map(|row| format!("row `{row}`")).collect();
    let places: Vec<String> = tests_of
        .iter()
        .map(|(context, layer)| {
            layer.as_ref().map_or_else(
                || format!("context `{context}`"),
                |layer| format!("layer `{layer}` of context `{context}`"),
            )
        })
        .collect();
    let exception = if places.is_empty() {
        String::new()
    } else {
        format!(
            " The tests of a crate in {} alone may depend on `{b}`.",
            joined(&places)
        )
    };
    Verdict::Breaks(Breach {
        lint: HOSTS_ALONE,
        message: format!(
            "`{a}`, in {}, {} `{b}`, in {}, and only {} may import layer `{layer}`.{exception}",
            from.place.shown(),
            verb(dependency.section),
            to.place.shown(),
            joined(&rows)
        ),
        fix: format!("Depend on the port that `{b}` implements, and let a host pass `{b}` in."),
    })
}

/// Whether a place is one of `tests_of`: its context, or its context's layer.
fn reaches(place: &Place, tests_of: &[(String, Option<String>)]) -> bool {
    let Place::Layer { context, layer } = place else {
        return false;
    };
    tests_of.iter().any(|(allowed, narrower)| {
        allowed == context && narrower.as_ref().is_none_or(|narrower| narrower == layer)
    })
}

/// `MAP-003` for an import of a row that the importer's row never imports.
fn never(table: &Table, from: &Placed<'_>, to: &Placed<'_>, verb: &str) -> Option<Breach> {
    let row = from.place.row(table)?;
    let target = to.place.row(table)?;
    let (_, found) = table.row(row)?;
    found.never_imports.iter().any(|never| never == target).then(|| Breach {
        lint: NEVER,
        message: format!(
            "`{}`, in row `{row}`, {verb} `{}`, in {}, and row `{row}` never imports row `{target}`.",
            from.member.word,
            to.member.word,
            to.place.shown()
        ),
        fix: format!("Remove the dependency: row `{row}` may import {}.", quoted(&found.may_import)),
    })
}

/// Whether the map allows the import, with the additions in tests.
fn allowed(table: &Table, from: &Placed<'_>, to: &Placed<'_>, section: Section) -> bool {
    match (&from.place, &to.place) {
        (Place::Row(row), _) => to.place.row(table).is_some_and(|target| {
            table
                .row(row)
                .is_some_and(|(_, found)| found.may_import.iter().any(|name| name == target))
        }),
        (Place::Layer { layer, .. }, Place::Row(row)) => table
            .layer(layer)
            .is_some_and(|(_, found)| found.may_import.contains(row)),
        (
            Place::Layer { context, layer },
            Place::Layer {
                context: other,
                layer: theirs,
            },
        ) => {
            let by_layer = table
                .layer(layer)
                .is_some_and(|(_, found)| found.may_import.contains(theirs));
            (by_layer && by_context(table, context, other, theirs))
                || for_tests(table, from, to, section)
        }
        (Place::Layer { .. }, Place::Tool(_)) | (Place::Tool(_), _) => false,
    }
}

/// Whether a context may import a layer of `other`: always its own.
fn by_context(table: &Table, context: &str, other: &str, layer: &str) -> bool {
    context == other
        || table.contexts.iter().any(|known| {
            known.name == context
                && known
                    .may_import
                    .iter()
                    .any(|(that, theirs)| that == other && theirs == layer)
        })
}

/// Whether `to` is a test crate of `from`'s context that `from` reaches: in
/// its tests, or as the test crate's own port.
fn for_tests(table: &Table, from: &Placed<'_>, to: &Placed<'_>, section: Section) -> bool {
    let (
        Place::Layer { context, layer },
        Place::Layer {
            context: other,
            layer: theirs,
        },
    ) = (&from.place, &to.place)
    else {
        return false;
    };
    let Some((_, found)) = table.layer(theirs) else {
        return false;
    };
    let (a, b) = (&from.member.word, &to.member.word);
    context == other
        && ((section == Section::Tests && test_crate(table, to))
            || (layer == theirs
                && found
                    .test_suffixes
                    .iter()
                    .any(|suffix| *a == format!("{b}{suffix}"))))
}

/// Whether a crate is a fake or a suite: in a layer with `test_suffixes`, and
/// named with one of them.
fn test_crate(table: &Table, placed: &Placed<'_>) -> bool {
    let Place::Layer { layer, .. } = &placed.place else {
        return false;
    };
    table.layer(layer).is_some_and(|(_, found)| {
        found
            .test_suffixes
            .iter()
            .any(|suffix| placed.member.word.ends_with(suffix.as_str()))
    })
}

/// `MAP-001`, with the list that refused it.
fn refused(table: &Table, from: &Placed<'_>, to: &Placed<'_>, dependency: &Dependency) -> Breach {
    let (a, b) = (&from.member.word, &to.member.word);
    let reason = match (&from.place, &to.place) {
        (
            Place::Layer { context, .. },
            Place::Layer {
                context: other,
                layer,
                ..
            },
        ) if !by_context(table, context, other, layer) => {
            let reach: Vec<String> = table
                .contexts
                .iter()
                .find(|known| &known.name == context)
                .map_or_else(Vec::new, |known| {
                    known
                        .may_import
                        .iter()
                        .map(|(that, theirs)| format!("{that}.{theirs}"))
                        .collect()
                });
            if reach.is_empty() {
                format!("context `{context}` imports nothing of another context")
            } else {
                format!(
                    "of another context, context `{context}` may import only {}",
                    quoted(&reach)
                )
            }
        }
        (Place::Layer { layer, .. }, _) => {
            let list = table
                .layer(layer)
                .map_or_else(Vec::new, |(_, found)| found.may_import.clone());
            format!("layer `{layer}` {}", may(&list))
        }
        (Place::Row(row) | Place::Tool(row), _) => {
            let list = table
                .row(row)
                .map_or_else(Vec::new, |(_, found)| found.may_import.clone());
            format!("{} {}", from.place.shown(), may(&list))
        }
    };
    let fix = format!(
        "Remove the dependency, or move what `{a}` needs into a crate that it may import. `crates/map.toml` says what each row, context and layer may import."
    );
    Breach {
        lint: IMPORTS,
        message: format!(
            "`{a}`, in {}, {} `{b}`, in {}, and {reason}.",
            from.place.shown(),
            verb(dependency.section),
            to.place.shown()
        ),
        fix,
    }
}

/// What a list allows, as the end of a sentence.
fn may(list: &[String]) -> String {
    if list.is_empty() {
        "imports nothing of the workspace".to_owned()
    } else {
        format!("may import only {}", quoted(list))
    }
}
