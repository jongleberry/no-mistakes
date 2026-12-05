const { readChangedFiles } = require("./pr-diff-scope.cjs");
const { allJobs, formatScopeOutputs, selectRustCrates } = require("./rust-crate-scope.cjs");
const { isRustInput } = require("./rust-input-scope.cjs");

const triggersRust = isRustInput;

function rustRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersRust(path));
}

if (require.main === module) {
  const selection = process.argv.includes("--all")
    ? { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) }
    : selectRustCrates(readChangedFiles(), { triggersRust });
  process.stdout.write(formatScopeOutputs(selection));
}

module.exports = { rustRequired, triggersRust };
