#!/usr/bin/env node
// Runs the program that npm installed for this platform. Downloads nothing.
"use strict";

const { spawnSync } = require("node:child_process");

const name = `curricle-${process.platform}-${process.arch}`;
const program = process.platform === "win32" ? "curricle.exe" : "curricle";

let path;
try {
  path = require.resolve(`${name}/bin/${program}`);
} catch {
  console.error(
    `Curricle has no program for ${process.platform} ${process.arch}, or npm did not install ${name}.\n` +
      "If you installed with --omit=optional, install again without it. Other ways to install: https://github.com/MatteoVincenti/curricle",
  );
  process.exit(1);
}

const result = spawnSync(path, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error(`Curricle did not start: ${result.error.message}`);
  process.exit(1);
}
process.exit(result.status ?? 1);
