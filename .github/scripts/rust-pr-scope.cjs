const { readChangedFiles } = require("./pr-diff-scope.cjs");
const { allJobs, formatScopeOutputs, selectRustCrates } = require("./rust-crate-scope.cjs");
const { isNativeInput, isRustInput } = require("./rust-input-scope.cjs");

const triggersRust = isRustInput;
const triggersNative = isNativeInput;

function rustRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersRust(path));
}

function nativeRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersNative(path));
}

if (require.main === module) {
  const all = process.argv.includes("--all");
  const changes = all ? null : readChangedFiles();
  const selection = all
    ? { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) }
    : selectRustCrates(changes, { triggersRust });
  const native = all ? true : nativeRequired(changes);
  process.stdout.write(`${formatScopeOutputs(selection)}native=${native}\n`);
}

module.exports = { nativeRequired, rustRequired, triggersNative, triggersRust };
