import copies from "../../scripts/skill-references.json" with { type: "json" };
import { isDocsOnlyPath } from "./docs-only-scope.mts";
import { readChangedFiles } from "./pr-diff-scope.mts";
import { allJobs, formatScopeOutputs, selectRustCrates } from "./rust-crate-scope.mts";
import { isNativeInput, isRustInput, isRustSourceInput } from "./rust-input-scope.mts";

const triggersRust = isRustInput;
const triggersNative = isNativeInput;

function rustRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersRust(path));
}

function nativeRequired(changes) {
  return changes.length === 0 || changes.some(({ path }) => triggersNative(path));
}

// Reverse dependencies still need Rust tests. Only the direct owners tell us
// whether the diff changes the CLI or addon itself.
export function internalRustOnly(changes, selection) {
  return Boolean(
    selection.direct &&
    // Linux API shard 1 owns the dedicated cross-runtime contract tests.
    !selection.jobs["rust-lockfile"] &&
    !selection.jobs["rust-actions-rules"] &&
    !selection.direct.has("no-mistakes-core") &&
    !selection.direct.has("no-mistakes") &&
    !selection.direct.has("no-mistakes-napi") &&
    changes.every(({ path }) => /^crates\/[^/]+\/src\/.+\.rs$/.test(path)),
  );
}

export function shadowRequired(changes) {
  return (
    changes.length === 0 ||
    changes.some(({ path }) => path.startsWith("packages/") || /\.[cm]?[jt]sx?$/i.test(path))
  );
}

// Section copies also contain hand-written plugin content. Only whole-file
// copies inherit the source page's test scope.
const bundledDocs = new Set(
  copies
    .filter(({ doc, kind }) => kind === "pure" && isDocsOnlyPath(doc))
    .map(({ doc }) => {
      const target = doc.startsWith("docs/rules/") ? doc.slice("docs/".length) : doc;
      return `plugins/no-mistakes/skills/no-mistakes/references/${target}`;
    }),
);

export function validationScope(changes) {
  const inputs = changes.filter(({ path }) => triggersRust(path));
  const source =
    changes.length === 0 ||
    inputs.some(({ path }) => path.startsWith(".github/") || isRustSourceInput(path));
  const contracts =
    !source &&
    inputs.length > 0 &&
    inputs.every(
      ({ path }) => (path.startsWith("docs/") && isDocsOnlyPath(path)) || bundledDocs.has(path),
    );
  return { source, contracts };
}

function selectScope(changes) {
  const full = { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) };
  if (!changes) return { selection: full };
  const selection = selectRustCrates(changes, { triggersRust });
  // A nonempty diff without a crate set already failed graph loading. Never retry it.
  if (process.env.PR_VALIDATION !== "true" || (changes.length && !selection.selectedCrates)) {
    return { selection };
  }
  try {
    return { selection, validation: validationScope(changes) };
  } catch (error) {
    console.error(`Could not resolve Rust path owners; selecting all crates: ${error.message}`);
    return { selection: full };
  }
}

// The CLI's whole stdout. In-process callers share the manifest read and any full graph already loaded.
export function scopeOutput(changes, { all = false } = {}) {
  const { selection, validation } = selectScope(changes);
  let output = "";
  if (internalRustOnly(changes, selection)) output += "internal-rust=true\n";
  if (!all && !shadowRequired(changes)) output += "shadow=false\n";
  if (validation) {
    const { source, contracts } = validation;
    output += `rust-source=${source}\ndocs-contracts=${contracts}\n`;
  }
  const native = all ? true : nativeRequired(changes);
  return `${output}${formatScopeOutputs(selection)}native=${native}\n`;
}

if (import.meta.main) {
  const all = process.argv.includes("--all");
  process.stdout.write(scopeOutput(all ? null : readChangedFiles(), { all }));
}

export { nativeRequired, rustRequired, triggersNative, triggersRust };
