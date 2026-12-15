// Resolves the git diff base for workflow path-scoping steps.
// Merge groups use full scope unless the caller passes the queue's base commit
// (github.event.merge_group.base_sha); that base must be an ancestor of the head.
// Pull requests use the PR base. Pushes and manual dispatches run full suites.
// Any missing, non-ancestor, or unfetchable base falls back to empty (full scope).

import { spawnSync } from "node:child_process";

const SHA_RE = /^[0-9a-f]{40}$/;
const ZERO_SHA = "0000000000000000000000000000000000000000";
const DEFAULT_MAX_DEEPEN_ATTEMPTS = 4;
const DEFAULT_DEEPEN_STEP = 50;

function isValidSha(value) {
  return typeof value === "string" && SHA_RE.test(value) && value !== ZERO_SHA;
}

function ensureAncestor({
  baseSha,
  headSha,
  cwd,
  maxDeepenAttempts = DEFAULT_MAX_DEEPEN_ATTEMPTS,
  deepenStep = DEFAULT_DEEPEN_STEP,
}) {
  if (!isValidSha(baseSha) || !isValidSha(headSha)) {
    return { ok: false, reason: "invalid base or head SHA" };
  }
  const git = (args) => spawnSync("git", args, { encoding: "utf8", cwd });
  const hasCommit = (sha) => git(["cat-file", "-e", `${sha}^{commit}`]).status === 0;

  if (!hasCommit(headSha)) {
    if (git(["fetch", "--no-tags", "--depth=1", "origin", headSha]).status !== 0) {
      return { ok: false, reason: `head commit ${headSha} could not be fetched` };
    }
  }
  if (!hasCommit(baseSha)) {
    if (git(["fetch", "--no-tags", "--depth=1", "origin", baseSha]).status !== 0) {
      return { ok: false, reason: `base commit ${baseSha} could not be fetched` };
    }
  }
  if (git(["merge-base", "--is-ancestor", baseSha, headSha]).status === 0) {
    return { ok: true };
  }

  const shallow = git(["rev-parse", "--is-shallow-repository"]).stdout?.trim() === "true";
  if (shallow) {
    for (let attempt = 0; attempt < maxDeepenAttempts; attempt += 1) {
      if (git(["fetch", "--no-tags", `--deepen=${deepenStep}`, "origin", headSha]).status !== 0) {
        break;
      }
      if (git(["merge-base", "--is-ancestor", baseSha, headSha]).status === 0) {
        return { ok: true };
      }
    }
  }
  return { ok: false, reason: `base commit ${baseSha} is not an ancestor of ${headSha}` };
}

function resolveDiffBase(options) {
  const { event, head, prBase, mergeGroupBase, cwd } = options;

  if (event === "pull_request") {
    return isValidSha(prBase)
      ? { baseSha: prBase, reason: "pull_request base" }
      : { baseSha: "", reason: "missing pull_request base" };
  }
  if (event === "merge_group" && mergeGroupBase !== undefined) {
    if (!isValidSha(mergeGroupBase)) return { baseSha: "", reason: "missing merge_group base" };
    const ancestry = ensureAncestor({ baseSha: mergeGroupBase, headSha: head, cwd });
    return ancestry.ok
      ? { baseSha: mergeGroupBase, reason: "merge_group base" }
      : { baseSha: "", reason: ancestry.reason };
  }
  return { baseSha: "", reason: `event ${event} uses full scope` };
}

function parseArgs(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!flag.startsWith("--")) {
      throw new Error(`Unexpected argument: ${flag}`);
    }
    const value = argv[index + 1];
    if (value === undefined) {
      throw new Error(`Missing value for ${flag}`);
    }
    index += 1;
    switch (flag) {
      case "--event":
        options.event = value;
        break;
      case "--head":
        options.head = value;
        break;
      case "--pr-base":
        options.prBase = value;
        break;
      case "--merge-group-base":
        options.mergeGroupBase = value;
        break;
      default:
        throw new Error(`Unknown flag: ${flag}`);
    }
  }
  return options;
}

if (import.meta.main) {
  const options = parseArgs(process.argv.slice(2));
  if (!options.event) {
    throw new Error(
      "usage: push-diff-base.mts --event <name> [--pr-base <sha>] [--head <sha> --merge-group-base <sha>]",
    );
  }
  const result = resolveDiffBase(options);
  if (!result.baseSha && options.event === "merge_group" && options.mergeGroupBase !== undefined) {
    process.stderr.write(`push-diff-base: ${result.reason}; falling back to full scope\n`);
  }
  process.stdout.write(`${result.baseSha}\n`);
}

export { resolveDiffBase };
