// SPDX-License-Identifier: Apache-2.0
//! The census on the program's tree, which it passes, and on a tree with a
//! leaf, or a run, made wrong for each check, which that check fails; and the
//! two shared reasons that no line provokes, a fault of the program and the
//! time limit, held once, here.

use munus_cli::{Command, Ran, Tree};
use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, LeafError, NextAction, Open, Outcome, Path, Reason, Refusal, Text};

use crate::census::{CHECKS, Given, census, run};

/// What a test or a helper of it gives back when a step fails.
pub type Failed = Box<dyn std::error::Error>;

/// Returns an empty tree, which meets the schema of `describe`'s result.
fn empty() -> Value {
    json!({ "tree": { "leaves": [] } })
}

/// Succeeds with an empty tree for a line with no name, and refuses `unknown_name` for one with a name, offering the listing.
pub fn fine(_: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return Ok((
            Outcome::Result {
                args,
                result: empty(),
            },
            Vec::new(),
        ));
    };
    let refusal = Refusal::unknown_name(&Text::new(&name)?);
    let listing = NextAction::new(
        Text::new("munus describe")?,
        Text::new("List every command of the tree")?,
    );
    Ok((
        Outcome::Refusal {
            args: Some(args),
            refusal,
        },
        vec![listing],
    ))
}

/// Returns a leaf at `path` that passes every check, as `run` runs it: it
/// takes `describe`'s words; lists `unknown_name`, `unknown_option`,
/// `invalid_usage` and the shared reasons; and states a line of its own for
/// each of the three: `munus <path> qqq`, `munus <path> --undeclared` and
/// `munus <path> word`, a key with no name.
pub fn planted(path: &str, run: munus_cli::Run) -> Result<Command, Failed> {
    let tree = munus_cli::tree()?;
    let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    let mut leaf = describe.leaf().clone();
    leaf.path = Path::new(path)?;
    leaf.template = Text::new(&format!("munus {path} [<name>]"))?;
    leaf.examples = vec![Text::new(&format!("munus {path}"))?];
    let stated = [
        (Reason::UnknownName, "qqq"),
        (Reason::UnknownOption, "--undeclared"),
        (Reason::InvalidUsage, "word"),
    ];
    leaf.errors = stated
        .iter()
        .map(|(reason, _)| *reason)
        .chain(munus_cli::SHARED_REASONS)
        .map(LeafError::from)
        .collect();
    let mut command = Command::new(leaf, describe.resolver(), run);
    for (reason, word) in stated {
        command = command.refusing(reason, Text::new(&format!("munus {path} {word}"))?);
    }
    Ok(command)
}

/// Returns the program's tree with `command`.
pub fn with(command: Command) -> Result<Tree, Failed> {
    let mut commands = munus_cli::tree()?.commands().to_vec();
    commands.push(command);
    Ok(Tree::new(commands))
}

/// Returns the program's tree with the leaf at `path`, changed by `change`.
fn changed(
    path: &str,
    run: munus_cli::Run,
    change: impl FnOnce(&mut Leaf),
) -> Result<Tree, Failed> {
    let command = planted(path, run)?;
    let mut leaf = command.leaf().clone();
    change(&mut leaf);
    let mut again = Command::new(leaf, command.resolver(), command.runner());
    for (reason, line) in command.refusing_lines() {
        again = again.refusing(*reason, line.clone());
    }
    with(again)
}

/// Returns the checks that find the leaf at `path` of `tree`, each once, in the census's order.
fn failed(tree: &Tree, path: &str) -> Vec<&'static str> {
    let mut checks: Vec<&str> = census(tree)
        .into_iter()
        .filter(|finding| finding.leaf == path)
        .map(|finding| finding.check)
        .collect();
    checks.dedup();
    checks
}

#[test]
fn the_program_s_tree_passes_every_check() -> Result<(), Failed> {
    let findings = census(&munus_cli::tree()?);
    assert!(findings.is_empty(), "{findings:#?}");
    assert_eq!(CHECKS.len(), 13);
    Ok(())
}

#[test]
fn a_planted_leaf_made_right_passes_every_check() -> Result<(), Failed> {
    let findings = census(&with(planted("fine", fine)?)?);
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// Nests its result past what a reader reads.
#[expect(
    clippy::unnecessary_wraps,
    reason = "its signature is `munus_cli::Run`'s, which a leaf that can fail needs"
)]
fn deep(_: &Tree, args: Map<String, Value>) -> Ran {
    let mut result = empty();
    for _ in 0..200 {
        result = json!([result]);
    }
    Ok((Outcome::Result { args, result }, Vec::new()))
}

#[test]
fn one_line_fails_a_leaf_that_meets_a_fault() -> Result<(), Failed> {
    assert!(failed(&with(planted("deep", deep)?)?, "deep").contains(&"one line"));
    Ok(())
}

#[test]
fn help_fails_a_tree_whose_help_is_not_the_leaf_s_declaration() -> Result<(), Failed> {
    let alone = Tree::new(vec![planted("fine", fine)?]);
    assert!(failed(&alone, "fine").contains(&"help"));
    Ok(())
}

#[test]
fn exit_classes_fail_a_run_whose_status_is_not_its_line_s_class() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let mut refused = run(
        &tree,
        "describe",
        vec!["describe".to_owned(), "refsued".to_owned()],
        Given::Example,
    );
    assert_eq!(
        crate::census::checks_of("exit classes")(&tree, std::slice::from_ref(&refused)),
        Vec::new()
    );
    refused.status = 0;
    let findings = crate::census::checks_of("exit classes")(&tree, std::slice::from_ref(&refused));
    assert_eq!(findings.len(), 1, "{findings:#?}");
    Ok(())
}

#[test]
fn effect_fails_a_destructive_leaf_without_yes_and_an_effect_unknown() -> Result<(), Failed> {
    let destructive = changed("drop", fine, |leaf| {
        leaf.effect = Open::Known(Effect::Destructive);
    })?;
    assert_eq!(failed(&destructive, "drop"), ["effect"]);
    let mut declared = serde_json::to_value(planted("odd", fine)?.leaf())?;
    if let Some(effect) = declared.get_mut("effect") {
        *effect = json!("explode");
    }
    let odd: Leaf = serde_json::from_value(declared)?;
    assert_eq!(
        failed(&changed("odd", fine, |leaf| *leaf = odd)?, "odd"),
        ["effect"]
    );
    Ok(())
}

#[test]
fn examples_fail_a_leaf_with_none_or_one_of_another_leaf() -> Result<(), Failed> {
    let bare = changed("bare", fine, |leaf| leaf.examples.clear())?;
    assert_eq!(failed(&bare, "bare"), ["examples"]);
    let another = Text::new("munus describe grant")?;
    let elsewhere = changed("elsewhere", fine, |leaf| leaf.examples = vec![another])?;
    assert_eq!(failed(&elsewhere, "elsewhere"), ["examples"]);
    Ok(())
}

#[test]
fn time_limit_fails_a_run_past_the_limit_that_gives_no_retry() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let words = vec!["describe".to_owned()];
    let past = run(&tree, "describe", words.clone(), Given::Past);
    let check = crate::census::checks_of("time limit");
    assert_eq!(check(&tree, std::slice::from_ref(&past)), Vec::new());
    let mut answered = run(&tree, "describe", words, Given::Example);
    answered.given = Given::Past;
    assert_eq!(check(&tree, std::slice::from_ref(&answered)).len(), 1);
    Ok(())
}

/// Refuses as if the line had never been resolved.
fn forgetful(_: &Tree, _: Map<String, Value>) -> Ran {
    let refusal = Refusal::unknown_name(&Text::new("x")?);
    Ok((
        Outcome::Refusal {
            args: None,
            refusal,
        },
        vec![NextAction::new(
            Text::new("munus describe")?,
            Text::new("List the tree")?,
        )],
    ))
}

#[test]
fn args_fail_a_leaf_whose_output_drops_the_arguments_it_resolved() -> Result<(), Failed> {
    assert!(failed(&with(planted("forgetful", forgetful)?)?, "forgetful").contains(&"args"));
    Ok(())
}

#[test]
fn template_fails_a_leaf_that_names_no_parameter_or_another_path() -> Result<(), Failed> {
    let unnamed = Text::new("munus who <who>")?;
    assert_eq!(
        failed(
            &changed("who", fine, |leaf| leaf.template = unnamed)?,
            "who"
        ),
        ["template"]
    );
    let elsewhere = Text::new("munus elsewhere")?;
    assert_eq!(
        failed(
            &changed("other", fine, |leaf| leaf.template = elsewhere)?,
            "other"
        ),
        ["template"]
    );
    let loud = Text::new("munus loud [--loud] [<name>]")?;
    assert_eq!(
        failed(&changed("loud", fine, |leaf| leaf.template = loud)?, "loud"),
        ["template"]
    );
    Ok(())
}

/// Succeeds with a result that no description is, a description being an
/// object of one key; refuses a name as the others do.
fn shapeless(tree: &Tree, args: Map<String, Value>) -> Ran {
    if args.contains_key("name") {
        return fine(tree, args);
    }
    Ok((
        Outcome::Result {
            args,
            result: json!({ "leaf": 1, "tree": 2 }),
        },
        Vec::new(),
    ))
}

#[test]
fn schemas_fail_a_leaf_whose_result_does_not_meet_its_schema_or_has_none() -> Result<(), Failed> {
    assert_eq!(
        failed(&with(planted("shapeless", shapeless)?)?, "shapeless"),
        ["schemas"]
    );
    let unschemed = changed("unschemed", fine, |leaf| {
        leaf.result.insert("type".to_owned(), json!(7));
    })?;
    assert!(failed(&unschemed, "unschemed").contains(&"schemas"));
    Ok(())
}

/// Refuses its name with sixty next actions, each a command of the tree.
fn verbose(tree: &Tree, args: Map<String, Value>) -> Ran {
    if !args.contains_key("name") {
        return fine(tree, args);
    }
    let refusal = Refusal::unknown_name(&Text::new("qqq")?);
    let next = NextAction::new(
        Text::new("munus describe describe")?,
        Text::new("Describe the leaf that describes")?,
    );
    Ok((
        Outcome::Refusal {
            args: Some(args),
            refusal,
        },
        vec![next; 60],
    ))
}

#[test]
fn size_fails_a_leaf_past_a_tool_s_surface_and_a_refusal_past_its_bound() -> Result<(), Failed> {
    let long = Text::new(&"Describes it at a length that no tool's surface allows, ".repeat(4))?;
    assert_eq!(
        failed(
            &changed("wordy", fine, |leaf| leaf.description = long)?,
            "wordy"
        ),
        ["size"]
    );
    assert_eq!(
        failed(&with(planted("verbose", verbose)?)?, "verbose"),
        ["size"]
    );
    Ok(())
}

#[test]
fn keys_fail_a_leaf_whose_path_begins_with_a_key_of_describe() -> Result<(), Failed> {
    // The key is read as a key, so the leaf's own help, its refusing line and its next actions break with it.
    assert!(failed(&with(planted("code", fine)?)?, "code").contains(&"keys"));
    Ok(())
}

/// Refuses its name and offers, for the line `munus astray qqq`, the next action that `astray` declares by its name's text.
fn offering(name: &str, args: Map<String, Value>, offered: Vec<NextAction>) -> Ran {
    let refusal = Refusal::unknown_name(&Text::new(name)?);
    Ok((
        Outcome::Refusal {
            args: Some(args),
            refusal,
        },
        offered,
    ))
}

/// Offers a command that the tree does not have.
fn astray(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("munus clam")?,
            Text::new("Run a command that is not there")?,
        )],
    )
}

/// Offers no next action.
fn mute(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(&name, args, Vec::new())
}

/// Offers a next action that carries the caller's own word.
fn echo(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    let line = Text::new(&format!("munus describe --help {name}"))?;
    offering(
        &name,
        args,
        vec![NextAction::new(line, Text::new("Show the help")?)],
    )
}

/// Offers a template.
fn template_offered(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("munus describe <name>")?,
            Text::new("Describe a name")?,
        )],
    )
}

/// Offers a line that sets a variable first.
fn assigned(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("MUNUS_OUTPUT=json munus describe")?,
            Text::new("List the tree")?,
        )],
    )
}

/// Offers a line that the program refuses for usage.
fn misused(tree: &Tree, args: Map<String, Value>) -> Ran {
    let Some(name) = args.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return fine(tree, args);
    };
    offering(
        &name,
        args,
        vec![NextAction::new(
            Text::new("munus describe --bogus")?,
            Text::new("Describe")?,
        )],
    )
}

#[test]
fn next_actions_fail_each_kind_of_line_the_program_does_not_take() -> Result<(), Failed> {
    for (path, run) in [
        ("astray", astray as munus_cli::Run),
        ("mute", mute),
        ("echo", echo),
        ("offers-template", template_offered),
        ("assigned", assigned),
        ("misused", misused),
    ] {
        assert_eq!(
            failed(&with(planted(path, run)?)?, path),
            ["next actions"],
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn refusals_fail_a_leaf_whose_refusals_are_not_as_it_lists_them() -> Result<(), Failed> {
    let unstated = Command::new(
        planted("unstated", fine)?.leaf().clone(),
        munus_cli::tree()?.commands()[0].resolver(),
        fine,
    );
    assert_eq!(failed(&with(unstated)?, "unstated"), ["refusals"]);
    let unlisted = changed("unlisted", fine, |leaf| {
        leaf.errors
            .retain(|error| error.reason() != &Open::Known(Reason::UnknownName));
    })?;
    assert_eq!(failed(&unlisted, "unlisted"), ["refusals"]);
    let unshared = changed("unshared", fine, |leaf| {
        leaf.errors
            .retain(|error| error.reason() != &Open::Known(Reason::InternalError));
    })?;
    assert_eq!(failed(&unshared, "unshared"), ["refusals"]);
    let succeeding = planted("succeeding", shapeless)?;
    let succeeding = Command::new(succeeding.leaf().clone(), succeeding.resolver(), fine)
        .refusing(Reason::UnknownName, Text::new("munus succeeding")?);
    assert_eq!(failed(&with(succeeding)?, "succeeding"), ["refusals"]);
    Ok(())
}
