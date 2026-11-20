// SPDX-License-Identifier: Apache-2.0
// The cases of `munus.js`, the package that chooses, which the stage `release`
// of `cargo xtask verify` runs with `node packaging/npm/check.js`. Each lays
// out a `node_modules` in a folder of its own, under a scope that is no
// registry's, runs the launcher there, and holds what it does: with no
// platform's package it names the flags that leave one out, the repair for
// npm, pnpm and Yarn, and `MUNUS_BINARY`, and exits 1; `MUNUS_BINARY` runs
// the program it names, or says that nothing is there; the platform's
// package runs with the arguments and gives back its exit status; and the
// launcher's source asks no network. Prints one line a case; exits 1 when
// one fails. Never packed into a package.
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const launcher = fs.readFileSync(path.join(__dirname, "munus.js"), "utf8");
const scope = "@case";
const platform = `${process.platform}-${process.arch}`;
const results = [];

// A folder with the package that chooses installed, and with the platform's
// package when `program` is given: a shell script that answers.
function install(program) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "munus-chooser-"));
  const chooser = path.join(root, "node_modules", scope, "munus");
  fs.mkdirSync(path.join(chooser, "bin"), { recursive: true });
  fs.writeFileSync(path.join(chooser, "package.json"), JSON.stringify({ name: `${scope}/munus` }));
  fs.writeFileSync(path.join(chooser, "bin", "munus.js"), launcher);
  if (program !== undefined) {
    const bin = path.join(root, "node_modules", scope, platform, "bin");
    fs.mkdirSync(bin, { recursive: true });
    fs.writeFileSync(path.join(bin, "munus"), program, { mode: 0o755 });
  }
  return { root, script: path.join(chooser, "bin", "munus.js") };
}

function run(folder, args, env) {
  const clean = { PATH: process.env.PATH, ...env };
  return spawnSync(process.execPath, [folder.script, ...args], { cwd: folder.root, env: clean, encoding: "utf8" });
}

function holds(what, passed) {
  results.push([what, passed]);
}

const missing = run(install(), ["describe"], {});
const said = missing.stderr;
holds("with no platform's package it exits 1", missing.status === 1);
holds("it says that no package of the program for this platform is installed", said.includes(`no package of the program for ${platform} is installed`));
holds("it names the flags that leave optional dependencies out", said.includes("--no-optional") && said.includes("--omit=optional"));
holds("it gives the repair for npm, pnpm and Yarn", ["npm install --include=optional", "pnpm install --force", "yarn install --check-files"].every((line) => said.includes(line)));
holds("it names MUNUS_BINARY", said.includes("MUNUS_BINARY"));

const answer = "#!/bin/sh\necho \"ran $*\"\nexit 3\n";
const elsewhere = install();
const program = path.join(elsewhere.root, "built-munus");
fs.writeFileSync(program, answer, { mode: 0o755 });
const named = run(elsewhere, ["describe"], { MUNUS_BINARY: program });
holds("MUNUS_BINARY runs the program it names, with the arguments, and gives back its status", named.stdout === "ran describe\n" && named.status === 3);
const nothing = run(install(), ["describe"], { MUNUS_BINARY: path.join(os.tmpdir(), "no-such-munus") });
holds("MUNUS_BINARY that names no file exits 1 and says so", nothing.status === 1 && nothing.stderr.includes("no file is there"));

const installed = run(install(answer), ["describe", "--json"], {});
holds("the platform's package runs with the arguments, and its status comes back", installed.stdout === "ran describe --json\n" && installed.status === 3);

const required = [...launcher.matchAll(/require\("([^"]+)"\)/g)].map((found) => found[1]).sort();
const spawned = [...launcher.matchAll(/\b(spawnSync|spawn|execSync|execFileSync|exec|execFile|fork|fetch)\(([^,)]*)/g)].map((found) => `${found[1]}(${found[2]}`);
holds(
  "the launcher asks no network and spawns nothing but the program",
  JSON.stringify(required) === JSON.stringify(["../package.json", "node:child_process", "node:fs"]) &&
    JSON.stringify(spawned) === JSON.stringify(["spawnSync(binary"]) &&
    !/https?:\/\//.test(launcher),
);

for (const [what, passed] of results) {
  process.stdout.write(`${passed ? "pass" : "FAIL"}: ${what}\n`);
}
process.exit(results.every(([, passed]) => passed) ? 0 : 1);
