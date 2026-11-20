#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// Runs the program `munus` from the package of this platform, which npm
// installed beside this one as an optional dependency: `<scope>/<platform>-<arch>`,
// in this package's own scope; or, when `MUNUS_BINARY` is set, the program at
// that path. It downloads nothing and runs no install script: when neither is
// there, it says why, and how to repair the install, and exits 1.
"use strict";

const { spawnSync } = require("node:child_process");
const { existsSync } = require("node:fs");
const { name } = require("../package.json");

const scope = name.slice(0, name.indexOf("/"));
const platform = `${process.platform}-${process.arch}`;
const wanted = `${scope}/${platform}/bin/munus`;

function fail(lines) {
  process.stderr.write(lines.map((line) => `munus: ${line}\n`).join(""));
  process.exit(1);
}

let binary = process.env.MUNUS_BINARY;
if (binary) {
  if (!existsSync(binary)) {
    fail([`MUNUS_BINARY is \`${binary}\`, and no file is there.`]);
  }
} else {
  try {
    binary = require.resolve(wanted);
  } catch {
    fail([
      `no package of the program for ${platform} is installed: \`${scope}/${platform}\`, an optional dependency of \`${name}\`.`,
      "A package manager leaves optional dependencies out when it is told to, by `--no-optional` or `--omit=optional`",
      "(or `omit=optional` in `.npmrc`), and a lockfile written on another platform can lack this one's.",
      "Install again with optional dependencies:",
      "  npm:  npm install --include=optional   (if it is still missing: remove node_modules and package-lock.json, then npm install)",
      "  pnpm: pnpm install --force",
      "  Yarn: yarn install --check-files",
      `Or set MUNUS_BINARY to the path of a \`munus\` built for ${platform}, for example by \`cargo install munus\`.`,
      "This package downloads nothing.",
    ]);
  }
}

const run = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
if (run.error) {
  fail([`\`${binary}\` could not start: ${run.error.message}`]);
}
if (run.signal) {
  process.kill(process.pid, run.signal);
}
process.exit(run.status ?? 1);
