"use strict";

const { readFileSync, realpathSync } = require("node:fs");
const { perFileVisitor } = require("./oxlint-visitor");
const { createTargetMatcher } = require("./async-targets");
const { dirname, resolve } = require("node:path");

// The public npm CLI and Bun's built-in lint command call native lint once.
// Editors, fix passes, and unknown hosts have no invocation boundary available
// to a JS plugin, so stay per-file.
function oneShotCli(entry = process.argv[1], args = process.argv.slice(2)) {
  if (!entry || args.some((arg) => /^--(?:lsp|watch)(?:=|$)/.test(arg) || arg.startsWith("--fix")))
    return false;
  if (entry === "lint") {
    return typeof process.versions.bun === "string" && globalThis.Bun?.main === "";
  }
  try {
    const filename = realpathSync(entry);
    const root = resolve(dirname(filename), "..");
    const manifest = JSON.parse(readFileSync(resolve(root, "package.json"), "utf8"));
    return (
      manifest.name === "oxlint" &&
      typeof manifest.bin?.oxlint === "string" &&
      realpathSync(resolve(root, manifest.bin.oxlint)) === filename
    );
  } catch {
    return false;
  }
}

const activeOwners = new WeakMap();

function sourceOwner(context) {
  const owner = activeOwners.get(context);
  if (!owner) return null;
  owner.shared ??= oneShotCli();
  return owner.shared ? owner : null;
}

function sourcesUnavailable(context) {
  return activeOwners.get(context)?.sources === false;
}

function withSourceOwner(rule) {
  rule.createOnce = (context) => {
    const owner = { sources: null };
    return perFileVisitor(
      [...Object.keys(createTargetMatcher({}).visitors), "CallExpression"],
      () => {
        activeOwners.set(context, owner);
        return rule.create(context);
      },
      () => activeOwners.delete(context),
    );
  };
  return rule;
}

module.exports = { oneShotCli, sourceOwner, sourcesUnavailable, withSourceOwner };
