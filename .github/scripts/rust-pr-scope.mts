import { readChangedFiles } from "./pr-diff-scope.mts";
import { allJobs, formatScopeOutputs, selectRustCrates } from "./rust-crate-scope.mts";
import { isNativeInput, isRustInput } from "./rust-input-scope.mts";

const triggersRust = isRustInput;
const triggersNative = isNativeInput;

function rustRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersRust(path));
}

function nativeRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersNative(path));
}

if (import.meta.main) {
  const all = process.argv.includes("--all");
  const changes = all ? null : readChangedFiles();
  const selection = all
    ? { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) }
    : selectRustCrates(changes, { triggersRust });
  const native = all ? true : nativeRequired(changes);
  process.stdout.write(`${formatScopeOutputs(selection)}native=${native}\n`);
}

export { nativeRequired, rustRequired, triggersNative, triggersRust };
