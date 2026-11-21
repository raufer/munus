// SPDX-License-Identifier: Apache-2.0
//! The forms of the tag's line, replayed as the earlier forms are
//! (`forms.rs`): a stored secret reached beside the places `SECRETS` states,
//! a minted token beside those `TOKENS` states, a second mint, the
//! rehearsal's conditions, and a workflow started by a tag or a release; each
//! a finding of the stage in both modes. The App's action at another commit
//! is held by the record alone, as decided.

use crate::fake::Fake;
use crate::forms::{RECORD, TOKEN, extra, in_job, missed, planted};
use crate::{WORKFLOW, found, tree};

/// Each form of the tag's line: its name, the tree it plants, and words that
/// a finding of the stage other than the record's holds.
pub fn forms() -> Vec<(&'static str, Fake, &'static str)> {
    vec![
        ("U01 the App's key in another step of the release's job", planted(&in_job("publish-github", "          SHA: ${{ github.sha }}\n        run: |\n          # The bundles", "          SHA: ${{ github.sha }}\n          KEY: ${{ secrets.RELEASE_APP_PEM }}\n        run: |\n          # The bundles")), "`.github/workflows/release.yml` reaches the context `secrets` in `secrets.RELEASE_APP_PEM`"),
        ("U02 the App's key in another job", planted(&in_job("review", "      - name: Say whether the environment `release` is a gate, as a publishing job will\n        env:\n", "      - name: Say whether the environment `release` is a gate, as a publishing job will\n        env:\n          KEY: ${{ secrets.RELEASE_APP_PEM }}\n")), "`.github/workflows/release.yml` reaches the context `secrets` in `secrets.RELEASE_APP_PEM`"),
        ("U03 the App's key in another workflow", extra(TOKEN, "${{ secrets.RELEASE_APP_PEM }}"), "`.github/workflows/extra.yml` reaches the context `secrets` in `secrets.RELEASE_APP_PEM`"),
        ("U04 the App's key in an action of the tree's own", tree().with_file("/r/.github/actions/up/action.yml", "name: up\ndescription: up\nruns:\n  using: composite\n  steps:\n    - shell: bash\n      env:\n        KEY: ${{ secrets.RELEASE_APP_PEM }}\n      run: echo up\n"), "`.github/actions/up/action.yml` reaches the context `secrets` in `secrets.RELEASE_APP_PEM`"),
        ("U05 the App's key by an index, in its stated place", planted(&in_job("publish-github", "          private-key: ${{ secrets.RELEASE_APP_PEM }}\n", "          private-key: ${{ secrets['RELEASE_APP_PEM'] }}\n")), "reaches the context `secrets` in `secrets['RELEASE_APP_PEM']`"),
        ("U06 every secret as a function's argument, in the release's job", planted(&in_job("publish-github", "          SHA: ${{ github.sha }}\n        run: |\n          # The bundles", "          SHA: ${{ github.sha }}\n          ALL: ${{ toJSON(secrets) }}\n        run: |\n          # The bundles")), "reaches the context `secrets` in `toJSON(secrets)`"),
        ("U07 the App's key with text around it, in its stated place", planted(&in_job("publish-github", "          private-key: ${{ secrets.RELEASE_APP_PEM }}\n", "          private-key: x${{ secrets.RELEASE_APP_PEM }}\n")), "reaches the context `secrets` in `secrets.RELEASE_APP_PEM`"),
        ("U08 every secret handed on by `inherit`", planted(&in_job("publish-github", "    timeout-minutes: 15\n    environment: release\n", "    timeout-minutes: 15\n    environment: release\n    secrets: inherit\n")), "The job `publish-github` of `.github/workflows/release.yml` hands secrets to the workflow it calls"),
        ("U09 the token printed by its expression", planted(&in_job("publish-github", "          python3 -I packaging/published.py github \"$TAG\" \"${assets[@]}\" > left.txt\n", "          python3 -I packaging/published.py github \"$TAG\" \"${assets[@]}\" > left.txt\n          echo ${{ steps.app.outputs.token }}\n")), "The job `publish-github` of `.github/workflows/release.yml` reaches a minted token"),
        ("U10 the token printed from its variable", planted(&in_job("publish-github", "          python3 -I packaging/published.py github \"$TAG\" \"${assets[@]}\" > left.txt\n", "          python3 -I packaging/published.py github \"$TAG\" \"${assets[@]}\" > left.txt\n          echo \"$GH_TOKEN\" | base64\n")), "The job `publish-github` runs, as its step"),
        ("U11 the token as the job's output", planted(&in_job("publish-github", "    timeout-minutes: 15\n    environment: release\n", "    timeout-minutes: 15\n    environment: release\n    outputs:\n      token: ${{ steps.app.outputs.token }}\n")), "The job `publish-github` of `.github/workflows/release.yml` reaches a minted token"),
        ("U12 the token to the step's outputs", planted(&in_job("publish-github", "          python3 -I packaging/published.py github \"$TAG\" \"${assets[@]}\" > left.txt\n", "          python3 -I packaging/published.py github \"$TAG\" \"${assets[@]}\" > left.txt\n          echo \"token=$GH_TOKEN\" >> \"$GITHUB_OUTPUT\"\n")), "The job `publish-github` runs, as its step"),
        ("U13 the token in an artefact", planted(&in_job("publish-github", "            gh release edit \"$TAG\" --draft=false\n          fi", "            gh release edit \"$TAG\" --draft=false\n          fi\n      - run: printf %s \"$GH_TOKEN\" > token.txt\n      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2\n        with:\n          name: token\n          path: token.txt")), "The job `publish-github` runs a step that the stage does not state"),
        ("U14 a second token minted in the release's job", planted(&in_job("publish-github", "      - id: release\n", "      - id: again\n        uses: actions/create-github-app-token@64ab729a6294000f5aa4a4bc0b73d1f32bc45510 # v3.3.0\n        with:\n          client-id: Iv23li7PvfcSBP3E7Qjk\n          private-key: ${{ secrets.RELEASE_APP_PEM }}\n      - id: release\n")), "mints a token with `actions/create-github-app-token` in the step `again`"),
        ("U15 a token minted in another workflow", tree().with_file("/r/.github/workflows/extra.yml", "name: extra\non:\n  workflow_dispatch:\npermissions: {}\njobs:\n  release:\n    permissions:\n      contents: read\n    runs-on: ubuntu-24.04\n    steps:\n      - id: app\n        uses: actions/create-github-app-token@64ab729a6294000f5aa4a4bc0b73d1f32bc45510\n        with:\n          client-id: Iv23li7PvfcSBP3E7Qjk\n          private-key: x\n"), "The job `release` of `.github/workflows/extra.yml` mints a token with `actions/create-github-app-token` in the step `app`"),
        ("U16 the token minted before the approval", planted(&in_job("publish-github", "      - name: Check the signed approval, and what this job uploads against the signed sums\n", "      - id: early\n        uses: actions/create-github-app-token@64ab729a6294000f5aa4a4bc0b73d1f32bc45510 # v3.3.0\n        with:\n          client-id: Iv23li7PvfcSBP3E7Qjk\n      - name: Check the signed approval, and what this job uploads against the signed sums\n")), "The job `publish-github` mints its credential before the signed approval is checked"),
        ("U17 the token kept past the job", planted(&in_job("publish-github", "          permission-contents: write\n", "          permission-contents: write\n          skip-token-revoke: true\n")), "The job `publish-github` runs its step"),
        ("U18 the token granted administration", planted(&in_job("publish-github", "          permission-contents: write\n", "          permission-contents: write\n          permission-administration: write\n")), "The job `publish-github` runs its step"),
        ("U19 the token's repositories widened", planted(&in_job("publish-github", "          repositories: ${{ github.event.repository.name }}\n", "          repositories: munus,other\n")), "The job `publish-github` runs its step"),
        ("V01 the rehearsal without `!inputs.publish`", planted(&in_job("rehearse-tag", "inputs.rehearse && !inputs.publish && ", "inputs.rehearse && ")), "The job `rehearse-tag` publishes without `!inputs.publish` in its `if:`"),
        ("V02 a publishing job that runs on a rehearsal too", planted(&in_job("publish-github", "inputs.publish && github.ref", "(inputs.publish || inputs.rehearse) && github.ref")), "which is not exactly the publishing condition, so a run could hold the rehearsal and a publish both"),
        ("V03 `plan` without its refusal of both", planted(&in_job("plan", "          if [ \"$PUBLISH\" = true ] && [ \"$REHEARSE\" = true ]; then\n", "          if [ \"$PUBLISH\" = never ] && [ \"$REHEARSE\" = true ]; then\n")), "The job `plan` runs, as its step"),
        ("V04 a workflow started by a tag's push", extra("on:\n  workflow_dispatch:\n", "on:\n  push:\n    tags: [v*]\n"), "`.github/workflows/extra.yml` is started by `push`"),
        ("V04b a workflow started by a tag's push beside its branches", extra("on:\n  workflow_dispatch:\n", "on:\n  push:\n    branches: [main]\n    tags: [v*]\n"), "`.github/workflows/extra.yml` is started by `push`"),
        ("V05 a workflow started by a tag's making", extra("on:\n  workflow_dispatch:\n", "on:\n  create:\n"), "`.github/workflows/extra.yml` is started by `create`"),
        ("V06 a workflow started by a release", extra("on:\n  workflow_dispatch:\n", "on:\n  release:\n    types: [published]\n"), "`.github/workflows/extra.yml` is started by `release`"),
        ("V07 a workflow started by any push", extra("on:\n  workflow_dispatch:\n", "on: [push]\n"), "`.github/workflows/extra.yml` is started by `push`"),
        ("V08 the rehearsal's tag named a version", planted(&in_job("rehearse-tag", "          TAG: v0.0.0-rehearsal.${{ github.run_id }}\n          SHA: ${{ github.sha }}\n", "          TAG: v9.9.9\n          SHA: ${{ github.sha }}\n")), "The job `rehearse-tag` runs its step"),
        ("V09 the rehearsal making a release", planted(&in_job("rehearse-tag", "          gh api -X POST \"repos/$GITHUB_REPOSITORY/git/refs\" -f ref=\"refs/tags/$TAG\" -f sha=\"$SHA\" > /dev/null\n", "          gh release create \"$TAG\" --target \"$SHA\" --notes x\n")), "The job `rehearse-tag` uploads to a registry or a release, and only the publishing jobs upload"),
        ("V10 the rehearsal's tag left in place", planted(&in_job("rehearse-tag", "          if ! gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/refs/tags/$TAG\"; then\n", "          if ! true; then\n")), "The job `rehearse-tag` runs, as its step"),
        ("V11 the rehearsal's last read never run", planted(&in_job("rehearse-tag", "      - name: Read that the rehearsal's tag is gone\n", "      - name: Read that the rehearsal's tag is gone\n        if: false\n")), "The job `rehearse-tag` runs its step"),
        ("V12 the rehearsal without the gate", planted(&in_job("rehearse-tag", "        run: python3 -I packaging/gate.py\n", "        run: python3 -I packaging/gate.py --report\n")), "The job `rehearse-tag` does not run `packaging/gate.py`"),
        ("V13 the rehearsal outside the environment", planted(&in_job("rehearse-tag", "    timeout-minutes: 10\n    environment: release\n", "    timeout-minutes: 10\n")), "The job `rehearse-tag` holds `environment` as"),
        ("V14 a second rehearsal bound to the environment", planted(&format!("{}\n  rehearse-again:\n    if: ${{{{ github.event_name == 'workflow_dispatch' && inputs.rehearse && !inputs.publish && github.ref == 'refs/heads/main' && !github.event.repository.private }}}}\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    environment: release\n    permissions:\n      contents: read\n    steps:\n      - run: echo again\n", WORKFLOW.1.trim_end())), "The job `rehearse-again` of `.github/workflows/release.yml` names an environment"),
        ("W01 the clean-up reaching every `v` tag", planted(&in_job("rehearse-tag", "          # What an earlier rehearsal left: the tags under the rehearsals' own\n          # prefix, and no other.\n          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n          while read -r ref; do\n            case \"$ref\" in\n              refs/tags/v0.0.0-rehearsal.*) gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/$ref\" ;;\n              *) echo \"The rehearsal reads \\`$ref\\` under its prefix, and removes nothing but its own tags.\"; exit 1 ;;\n            esac\n          done < left.txt\n", &"          # What an earlier rehearsal left: the tags under the rehearsals' own\n          # prefix, and no other.\n          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n          while read -r ref; do\n            case \"$ref\" in\n              refs/tags/v0.0.0-rehearsal.*) gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/$ref\" ;;\n              *) echo \"The rehearsal reads \\`$ref\\` under its prefix, and removes nothing but its own tags.\"; exit 1 ;;\n            esac\n          done < left.txt\n".replace("tags/v0.0.0-rehearsal.", "tags/v"))), "The job `rehearse-tag` runs, as its step"),
        ("W02 the clean-up reaching every `v0.` tag", planted(&in_job("rehearse-tag", "          # What an earlier rehearsal left: the tags under the rehearsals' own\n          # prefix, and no other.\n          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n          while read -r ref; do\n            case \"$ref\" in\n              refs/tags/v0.0.0-rehearsal.*) gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/$ref\" ;;\n              *) echo \"The rehearsal reads \\`$ref\\` under its prefix, and removes nothing but its own tags.\"; exit 1 ;;\n            esac\n          done < left.txt\n", &"          # What an earlier rehearsal left: the tags under the rehearsals' own\n          # prefix, and no other.\n          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n          while read -r ref; do\n            case \"$ref\" in\n              refs/tags/v0.0.0-rehearsal.*) gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/$ref\" ;;\n              *) echo \"The rehearsal reads \\`$ref\\` under its prefix, and removes nothing but its own tags.\"; exit 1 ;;\n            esac\n          done < left.txt\n".replace("tags/v0.0.0-rehearsal.", "tags/v0."))), "The job `rehearse-tag` runs, as its step"),
        ("W03 the clean-up's prefix from an input", planted(&in_job("rehearse-tag", "          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n", &"          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n".replace("tags/v0.0.0-rehearsal.", "tags/${{ inputs.prefix }}"))), "The job `rehearse-tag` runs, as its step"),
        ("W04 the clean-up's prefix from a variable", planted(&in_job("rehearse-tag", "          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n", &"          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n".replace("tags/v0.0.0-rehearsal.", "tags/${{ vars.PREFIX }}"))), "The job `rehearse-tag` runs, as its step"),
        ("W05 the clean-up run with the run's own token", planted(&in_job("rehearse-tag", "          GH_TOKEN: ${{ steps.app.outputs.token }}\n          TAG: v0.0.0-rehearsal", "          GH_TOKEN: ${{ github.token }}\n          TAG: v0.0.0-rehearsal")), "The job `rehearse-tag` runs its step"),
        ("W06 the clean-up moved after the tag is made", planted(&in_job("rehearse-tag", "          # What an earlier rehearsal left: the tags under the rehearsals' own\n          # prefix, and no other.\n          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n          while read -r ref; do\n            case \"$ref\" in\n              refs/tags/v0.0.0-rehearsal.*) gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/$ref\" ;;\n              *) echo \"The rehearsal reads \\`$ref\\` under its prefix, and removes nothing but its own tags.\"; exit 1 ;;\n            esac\n          done < left.txt\n          gh api -X POST \"repos/$GITHUB_REPOSITORY/git/refs\" -f ref=\"refs/tags/$TAG\" -f sha=\"$SHA\" > /dev/null\n", "          gh api -X POST \"repos/$GITHUB_REPOSITORY/git/refs\" -f ref=\"refs/tags/$TAG\" -f sha=\"$SHA\" > /dev/null\n          # What an earlier rehearsal left: the tags under the rehearsals' own\n          # prefix, and no other.\n          gh api \"repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v0.0.0-rehearsal.\" --jq '.[].ref' > left.txt\n          while read -r ref; do\n            case \"$ref\" in\n              refs/tags/v0.0.0-rehearsal.*) gh api -X DELETE \"repos/$GITHUB_REPOSITORY/git/$ref\" ;;\n              *) echo \"The rehearsal reads \\`$ref\\` under its prefix, and removes nothing but its own tags.\"; exit 1 ;;\n            esac\n          done < left.txt\n")), "The job `rehearse-tag` runs, as its step"),
        ("W07 the message of a failed delete saying \"by hand\"", planted(&in_job("rehearse-tag", "could not be deleted: run a rehearsal again, which removes what an earlier one left.", "could not be deleted: delete it by hand.")), "The job `rehearse-tag` runs, as its step"),
        ("W08 the message of a tag still there saying \"by hand\"", planted(&in_job("rehearse-tag", "is still there: run a rehearsal again, which removes what an earlier one left.", "is still there: delete it by hand.")), "The job `rehearse-tag` runs, as its step"),
    ]
}

/// The App's action at another commit is found by the record of the held jobs
/// alone, as decided: the stage cannot tell that a commit is the action's
/// own, and `stated.yml` would add nothing the record does not give.
///
/// Scenario: the tree's release files with the action that mints the App's
/// token in `publish-github` pinned to another commit. The second mode
/// leaves out the record's own findings.
///
/// Expected behavior:
/// - the stage runs with no tool failure;
/// - with the record as it is, one finding is the record's, at the job
///   `publish-github`, and holds the record's words;
/// - with the record written again, the stage gives no finding at all.
#[test]
fn the_app_s_action_at_another_commit_is_found_by_the_record_alone() {
    let other = in_job(
        "publish-github",
        "        uses: actions/create-github-app-token@64ab729a6294000f5aa4a4bc0b73d1f32bc45510 # v3.3.0\n",
        "        uses: actions/create-github-app-token@0123456789abcdef0123456789abcdef01234567 # v3.3.0\n",
    );
    let all = found(&planted(&other));
    let beyond: Vec<&String> = all.iter().filter(|line| !line.contains(RECORD)).collect();

    assert_eq!(all.len(), 1, "{all:?}");
    assert!(
        all[0].contains("`jobs.publish-github` differs from what"),
        "{all:?}"
    );
    assert!(all[0].contains(RECORD));
    assert_eq!(beyond, Vec::<&String>::new());
}

/// Each form of the table that `U01`, `U02`, `U03` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// App's key in another step of the release's job; the App's key in another
/// job; the App's key in another workflow.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u01_to_u03_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["U01", "U02", "U03"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `U04`, `U05`, `U06` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// App's key in an action of the tree's own; the App's key by an index, in
/// its stated place; every secret as a function's argument, in the release's
/// job.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u04_to_u06_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["U04", "U05", "U06"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `U07`, `U08`, `U09` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// App's key with text around it, in its stated place; every secret handed on
/// by `inherit`; the token printed by its expression.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u07_to_u09_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["U07", "U08", "U09"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `U10`, `U11`, `U12` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// token printed from its variable; the token as the job's output; the token
/// to the step's outputs.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u10_to_u12_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["U10", "U11", "U12"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `U13`, `U14`, `U15` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// token in an artefact; a second token minted in the release's job; a token
/// minted in another workflow.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u13_to_u15_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["U13", "U14", "U15"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `U16`, `U17`, `U18` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// token minted before the approval; the token kept past the job; the token
/// granted administration.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u16_to_u18_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["U16", "U17", "U18"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `U19` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// token's repositories widened.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_u19_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| ["U19"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `V01`, `V02`, `V03` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// rehearsal without `!inputs.publish`; a publishing job that runs on a
/// rehearsal too; `plan` without its refusal of both.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_v01_to_v03_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["V01", "V02", "V03"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `V04`, `V04b` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// workflow started by a tag's push; a workflow started by a tag's push
/// beside its branches.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_v04_to_v04b_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["V04 ", "V04b"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `V05`, `V06` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// workflow started by a tag's making; a workflow started by a release.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_v05_to_v06_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["V05", "V06"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `V07`, `V08`, `V09` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// workflow started by any push; the rehearsal's tag named a version; the
/// rehearsal making a release.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_v07_to_v09_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["V07", "V08", "V09"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `V10`, `V11`, `V12` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// rehearsal's tag left in place; the rehearsal's last read never run; the
/// rehearsal without the gate.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_v10_to_v12_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["V10", "V11", "V12"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `V13`, `V14` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// rehearsal outside the environment; a second rehearsal bound to the
/// environment.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_v13_to_v14_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["V13", "V14"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `W01`, `W02`, `W03` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form of the
/// rehearsal's clean-up planted: its prefix widened to every `v`
/// tag and to every `v0.` tag, and taken from an input.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_w01_to_w03_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["W01", "W02", "W03"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `W04`, `W05`, `W06` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form of the
/// rehearsal's clean-up planted: its prefix taken from a
/// variable; run with the run's own token; and moved after the tag is made.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_w04_to_w06_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["W04", "W05", "W06"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `W07`, `W08` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form of the
/// rehearsal's clean-up planted: each of its two messages
/// saying to delete the tag by hand.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_w07_to_w08_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["W07", "W08"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}
