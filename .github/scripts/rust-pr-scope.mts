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

if (import.meta.main) {
  const all = process.argv.includes("--all");
  const changes = all ? null : readChangedFiles();
  const selection = all
    ? { rust: true, all: true, selectedCrates: null, jobs: allJobs(true) }
    : selectRustCrates(changes, { triggersRust });
  if (internalRustOnly(changes, selection)) process.stdout.write("internal-rust=true\n");
  if (!all && !shadowRequired(changes)) process.stdout.write("shadow=false\n");
  if (!all && process.env.PR_VALIDATION === "true") {
    const { source, contracts } = validationScope(changes);
    process.stdout.write(`rust-source=${source}\ndocs-contracts=${contracts}\n`);
  }
  const native = all ? true : nativeRequired(changes);
  process.stdout.write(`${formatScopeOutputs(selection)}native=${native}\n`);
}

export { nativeRequired, rustRequired, triggersNative, triggersRust };
