#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// Runs the program `munus` from the package of this platform, which npm
// installed beside this one as an optional dependency: `<scope>/<platform>-<arch>`,
// in this package's own scope. It downloads nothing and runs no install script.
"use strict";

const { spawnSync } = require("node:child_process");
const { name } = require("../package.json");

const scope = name.slice(0, name.indexOf("/"));
const platform = `${process.platform}-${process.arch}`;
const wanted = `${scope}/${platform}/bin/munus`;

let binary;
try {
  binary = require.resolve(wanted);
} catch {
  process.stderr.write(
    `munus: no package of the program for ${platform} is installed. ` +
      `npm installs \`${scope}/${platform}\` beside \`${name}\` where it exists; ` +
      "install with optional dependencies, or build the program with `cargo install munus`.\n",
  );
  process.exit(1);
}

const run = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
if (run.error) {
  process.stderr.write(`munus: \`${binary}\` could not start: ${run.error.message}\n`);
  process.exit(1);
}
if (run.signal) {
  process.kill(process.pid, run.signal);
}
process.exit(run.status ?? 1);
