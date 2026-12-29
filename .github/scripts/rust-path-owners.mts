// Derive crate ownership of external fixtures, compile-time includes, #[path] modules,
// and cross-crate insta snapshots by parsing Rust ASTs with ast-grep (tree-sitter-rust).

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

// Workspace-wide CI and config files must always fail open to all crates even when
// a test reads them with include_str!.
const WORKSPACE_WIDE_FILES = new Set([
  ".github/coverage-patch.yml",
  ".github/workflows/ci.yml",
  ".github/workflows/release.yml",
  ".no-mistakes.yml",
  "Cargo.lock",
  "Cargo.toml",
]);

const RUST_OWNER_RULES = `id: include-literal
language: rust
rule:
  kind: macro_invocation
  all:
    - has:
        field: macro
        regex: "^(?:(?:std|core)::)?include(?:_str|_bytes)?$"
    - has:
        kind: token_tree
        all:
          - has:
              kind: string_literal
              pattern: $LIT
          - not:
              has:
                kind: identifier
---
id: include-manifest-concat
language: rust
rule:
  kind: string_literal
  pattern: $LIT
  not:
    regex: '^"CARGO_MANIFEST_DIR"$'
  inside:
    kind: token_tree
    all:
      - has:
          kind: string_literal
          regex: '^"CARGO_MANIFEST_DIR"$'
          stopBy: end
      - inside:
          kind: macro_invocation
          has:
            field: macro
            regex: "^(?:(?:std|core)::)?include(?:_str|_bytes)?$"
          stopBy: end
---
id: path-attr
language: rust
rule:
  kind: attribute_item
  has:
    kind: attribute
    all:
      - has:
          kind: identifier
          regex: "^path$"
      - has:
          kind: string_literal
          pattern: $VAL
---
id: insta-with-settings
language: rust
rule:
  kind: macro_invocation
  all:
    - has:
        field: macro
        regex: "(?:^|::)with_settings$"
    - has:
        kind: identifier
        regex: "^snapshot_path$"
        stopBy: end
---
id: insta-prepend-false
language: rust
rule:
  kind: boolean_literal
  regex: "^false$"
  follows:
    regex: "^=>$"
    follows:
      kind: identifier
      regex: "^prepend_module_to_snapshot$"
  inside:
    kind: macro_invocation
    has:
      field: macro
      regex: "(?:^|::)with_settings$"
    stopBy: end
---
id: insta-snapshot-path-manifest
language: rust
rule:
  kind: string_literal
  pattern: $FMT
  not:
    regex: '^"CARGO_MANIFEST_DIR"$'
  inside:
    kind: token_tree
    all:
      - has:
          kind: string_literal
          regex: '^"CARGO_MANIFEST_DIR"$'
          stopBy: end
      - inside:
          kind: macro_invocation
          all:
            - has:
                field: macro
                regex: "(?:^|::)with_settings$"
            - has:
                kind: identifier
                regex: "^snapshot_path$"
                stopBy: end
          stopBy: end
---
id: insta-snapshot-path-literal
language: rust
rule:
  kind: string_literal
  pattern: $REL
  follows:
    regex: "^=>$"
    follows:
      kind: identifier
      regex: "^snapshot_path$"
  inside:
    kind: macro_invocation
    has:
      field: macro
      regex: "(?:^|::)with_settings$"
    stopBy: end
---
id: insta-assert-snapshot-name
language: rust
rule:
  kind: string_literal
  pattern: $NAME
  nthChild: 1
  inside:
    kind: token_tree
    follows:
      regex: "^!$"
      follows:
        kind: identifier
        regex: "^assert_(?:[a-z_]+_)?snapshot$"
    inside:
      kind: macro_invocation
      has:
        field: macro
        regex: "(?:^|::)with_settings$"
      stopBy: end
---
id: rule-id-const
language: rust
rule:
  kind: const_item
  all:
    - has:
        kind: visibility_modifier
    - has:
        field: name
        regex: "^RULE_ID$"
    - has:
        field: value
        kind: string_literal
        pattern: $VAL
---
id: actions-rule-id
language: rust
files:
  - crates/no-mistakes-actions-engine/src/ids.rs
rule:
  kind: const_item
  has:
    field: value
    kind: string_literal
    pattern: $VAL
---
id: fixture-string
language: rust
rule:
  kind: string_literal
  regex: '^"(?:/?(?:\\.\\./)*)?(?:fixtures|test-cases)/'
---
id: bare-fixture-root
language: rust
rule:
  kind: string_literal
  regex: '^"(?:/?(?:\\.\\./)+)(?:fixtures|test-cases)/?"$'
`;

const BARE_ROOT_CHILD_RULES = `id: bare-root-relative
language: rust
rule:
  kind: string_literal
  regex: '^"[a-zA-Z0-9._-]+/'
---
id: bare-root-call-pair
language: rust
rule:
  any:
    - kind: arguments
    - kind: token_tree
  all:
    - has:
        kind: string_literal
        pattern: $CAT
        nthChild: 1
    - has:
        kind: string_literal
        pattern: $SUB
        nthChild: 2
---
id: bare-root-join-chain
language: rust
rule:
  kind: call_expression
  all:
    - has:
        field: function
        kind: field_expression
        all:
          - has:
              field: field
              regex: "^join$"
          - has:
              field: value
              kind: call_expression
              all:
                - has:
                    field: function
                    kind: field_expression
                    has:
                      field: field
                      regex: "^join$"
                - has:
                    field: arguments
                    has:
                      kind: string_literal
                      pattern: $FIRST
    - has:
        field: arguments
        has:
          kind: string_literal
          pattern: $SECOND
`;

function unquoteRustString(raw) {
  if (!raw) return null;
  const trimmed = raw.startsWith('b"') || raw.startsWith('c"') ? raw.slice(1) : raw;
  if (!trimmed.startsWith('"') || !trimmed.endsWith('"')) return null;
  try {
    return JSON.parse(trimmed);
  } catch {
    return trimmed.slice(1, -1);
  }
}

function resolveRepoRelative(baseDir, rel) {
  if (!rel) return null;
  const cleaned = rel.startsWith("/") ? rel.slice(1) : rel;
  const joined = path.posix.normalize(path.posix.join(baseDir, cleaned));
  if (joined === "." || joined === ".." || joined.startsWith("../") || joined.startsWith("/")) {
    return null;
  }
  return joined;
}

function isWorkspaceWide(filePath) {
  return WORKSPACE_WIDE_FILES.has(filePath) || filePath.startsWith(".github/workflows/");
}

function isOutsideMember(resolved, member) {
  return Boolean(resolved && resolved !== member.dir && !resolved.startsWith(`${member.dir}/`));
}

function addOwner(map, key, crate) {
  let owners = map.get(key);
  if (!owners) {
    owners = new Set();
    map.set(key, owners);
  }
  owners.add(crate);
}

function memberForFile(filePath, members) {
  for (const member of members) {
    if (filePath === member.dir || filePath.startsWith(`${member.dir}/`)) return member;
  }
  return null;
}

function isWithinRange(inner, outer) {
  return (
    inner.range.byteOffset.start >= outer.range.byteOffset.start &&
    inner.range.byteOffset.end <= outer.range.byteOffset.end
  );
}

const INSTA_BUCKETS = {
  "insta-with-settings": "settings",
  "insta-prepend-false": "prependFalse",
  "insta-snapshot-path-manifest": "manifestPaths",
  "insta-snapshot-path-literal": "literalPaths",
  "insta-assert-snapshot-name": "names",
};

function groupInstaMatches(matches) {
  const byFile = new Map();
  for (const match of matches) {
    const field = INSTA_BUCKETS[match.ruleId];
    if (!field) continue;
    const file = match.file.replace(/\\/g, "/");
    let bucket = byFile.get(file);
    if (!bucket) {
      bucket = { settings: [], prependFalse: [], manifestPaths: [], literalPaths: [], names: [] };
      byFile.set(file, bucket);
    }
    bucket[field].push(match);
  }
  return byFile;
}

function resolveInstaSnapshotDir(file, member, bucket, block) {
  const manifestMatch = bucket.manifestPaths.find((entry) => isWithinRange(entry, block));
  if (manifestMatch) {
    const fmt = unquoteRustString(manifestMatch.metaVariables?.single?.FMT?.text);
    const rel = fmt?.startsWith("{}") ? fmt.slice(2) : fmt;
    return resolveRepoRelative(member.dir, rel);
  }
  const literalMatch = bucket.literalPaths.find((entry) => isWithinRange(entry, block));
  if (!literalMatch) return null;
  const rel = unquoteRustString(literalMatch.metaVariables?.single?.REL?.text);
  return resolveRepoRelative(path.posix.dirname(file), rel);
}

function collectInstaSnapshots(matches, members, snapshotOwners) {
  for (const [file, bucket] of groupInstaMatches(matches)) {
    const member = memberForFile(file, members);
    if (!member) continue;
    for (const block of bucket.settings) {
      if (!bucket.prependFalse.some((entry) => isWithinRange(entry, block))) continue;
      const snapDir = resolveInstaSnapshotDir(file, member, bucket, block);
      if (!isOutsideMember(snapDir, member)) continue;
      for (const nameMatch of bucket.names) {
        if (!isWithinRange(nameMatch, block)) continue;
        const name = unquoteRustString(nameMatch.metaVariables?.single?.NAME?.text);
        if (!name || /[\s/\\]/.test(name)) continue;
        addOwner(snapshotOwners, path.posix.join(snapDir, `${name}.snap`), member.name);
      }
    }
  }
}

function hasDisjointDescendant(prefix, closed, allEntries) {
  for (const [other, otherCrates] of allEntries) {
    if (other === prefix || !other.startsWith(prefix)) continue;
    for (const otherCrate of otherCrates) {
      if (!closed.has(otherCrate)) return true;
    }
  }
  return false;
}

function pruneSharedContainers(exactOwners, prefixOwners, dynamicBases, graph, expandReverseDeps) {
  const allEntries = [...exactOwners.entries(), ...prefixOwners.entries()];
  for (const [prefix, crates] of [...prefixOwners.entries()]) {
    if (prefix.replace(/\/$/, "").split("/").length > 2) continue;
    for (const crate of [...crates]) {
      const closed = expandReverseDeps([crate], graph);
      if (hasDisjointDescendant(prefix, closed, allEntries)) {
        crates.delete(crate);
        addOwner(dynamicBases, prefix, crate);
      }
    }
    if (crates.size === 0) prefixOwners.delete(prefix);
  }
}

function escapeRegex(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function childSegmentForBase(base, entryPath) {
  const rest = entryPath.slice(base.length).replace(/\/$/, "");
  if (!rest) return null;
  const segment = rest.split("/")[0];
  return segment && !/[\s*$:<>|?{}]/.test(segment) ? segment : null;
}

function collectDynamicCandidates(
  dynamicBases,
  exactOwners,
  prefixOwners,
  graph,
  expandReverseDeps,
) {
  const byCrate = new Map();
  const entries = [...exactOwners.entries(), ...prefixOwners.entries()];
  for (const [base, baseCrates] of dynamicBases) {
    for (const [entryPath, owners] of entries) {
      if (entryPath === base || !entryPath.startsWith(base)) continue;
      const segment = childSegmentForBase(base, entryPath);
      if (!segment) continue;
      const closed = expandReverseDeps(owners, graph);
      for (const crate of baseCrates) {
        if (closed.has(crate)) continue;
        let segMap = byCrate.get(crate);
        if (!segMap) {
          segMap = new Map();
          byCrate.set(crate, segMap);
        }
        let bases = segMap.get(segment);
        if (!bases) {
          bases = new Set();
          segMap.set(segment, bases);
        }
        bases.add(base);
      }
    }
  }
  return byCrate;
}

function recordDynamicChildPath(repoRoot, exactOwners, prefixOwners, resolved, crate) {
  if (!resolved || isWorkspaceWide(resolved) || /[\s*$:<>|?]/.test(resolved)) return;
  let stat = null;
  try {
    stat = fs.statSync(path.join(repoRoot, resolved));
  } catch {
    // Deleted fixture files/directories disappear from the checkout; keep both exact and prefix
    // entries so deleting the sole fixture still selects the crate whose test reads it.
    addOwner(exactOwners, resolved, crate);
    addOwner(prefixOwners, resolved.endsWith("/") ? resolved : `${resolved}/`, crate);
    return;
  }
  if (stat.isDirectory()) {
    addOwner(prefixOwners, resolved.endsWith("/") ? resolved : `${resolved}/`, crate);
  } else if (stat.isFile()) {
    addOwner(exactOwners, resolved, crate);
  }
}

function selectDynamicScanTargets(repoRoot, byCrate, graph, candidateFiles) {
  const memberByName = new Map(graph.members.map((member) => [member.name, member]));
  const dirs = [];
  const crateSet = new Set();
  const generalSegments = new Set();
  const ruleSegments = new Set();
  for (const [crate, segMap] of byCrate) {
    const member = memberByName.get(crate);
    if (!member || !fs.existsSync(path.join(repoRoot, member.dir))) continue;
    dirs.push(member.dir);
    crateSet.add(crate);
    for (const [seg, bases] of segMap) {
      for (const base of bases) {
        if (base === "test-cases/rules/") ruleSegments.add(seg);
        else generalSegments.add(seg);
      }
    }
  }
  const targets = candidateFiles
    ? candidateFiles.filter((file) => {
        const member = memberForFile(file, graph.members);
        return member && crateSet.has(member.name);
      })
    : dirs;
  return { targets, generalSegments, ruleSegments };
}

function buildDynamicScanRules(generalSegments, ruleSegments) {
  const rules = [];
  if (generalSegments.size > 0) {
    const pattern = `^"(?:${[...generalSegments].sort().map(escapeRegex).join("|")})(?:/|")`;
    rules.push(
      `id: dynamic-fixture-child\nlanguage: rust\nrule:\n  kind: string_literal\n  regex: '${pattern}'`,
    );
  }
  if (ruleSegments.size > 0) {
    // Rule IDs appear as plain config/assertion strings in core unit tests; only
    // attribute `test-cases/rules/` children when passed to a fixture/path loader.
    const pattern = `^"(?:${[...ruleSegments].sort().map(escapeRegex).join("|")})(?:/|")`;
    rules.push(
      `id: dynamic-rule-fixture-child\nlanguage: rust\nrule:\n  kind: string_literal\n  regex: '${pattern}'\n  inside:\n    kind: arguments\n    inside:\n      kind: call_expression\n      has:\n        field: function\n        regex: '(?i)(?:fixture|join|rules_path|test_cases)'`,
    );
  }
  return rules.join("\n---\n");
}

const TEST_FILE_PATH_RE = /(?:^|\/)(?:tests\.rs|.*_tests\.rs|tests\/)/;

function isTestRustFile(repoRoot, filePath, cache) {
  if (TEST_FILE_PATH_RE.test(filePath)) return true;
  if (cache.has(filePath)) return cache.get(filePath);
  let isTest = false;
  try {
    const content = fs.readFileSync(path.join(repoRoot, filePath), "utf8");
    isTest =
      /#\[\s*(?:cfg\s*\(\s*test\s*\)|(?:tokio::)?test\b)/.test(content) ||
      /(?:test-cases|fixtures)\//.test(content) ||
      /"(?:test-cases|fixtures)"/.test(content);
  } catch {
    isTest = true;
  }
  cache.set(filePath, isTest);
  return isTest;
}

function attributeDynamicContainerChildren(index) {
  const { repoRoot, dynamicBases, exactOwners, prefixOwners, graph, expandReverseDeps } = index;
  const byCrate = collectDynamicCandidates(
    dynamicBases,
    exactOwners,
    prefixOwners,
    graph,
    expandReverseDeps,
  );
  if (byCrate.size === 0) return;

  const { targets, generalSegments, ruleSegments } = selectDynamicScanTargets(
    repoRoot,
    byCrate,
    graph,
    index.candidateFiles,
  );
  if (targets.length === 0 || (generalSegments.size === 0 && ruleSegments.size === 0)) return;

  const rule = buildDynamicScanRules(generalSegments, ruleSegments);
  const stdout = execFileSync(
    "ast-grep",
    ["scan", "--inline-rules", rule, "--json=compact", ...targets],
    {
      cwd: repoRoot,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024,
      timeout: 30_000,
    },
  );
  const matches = stdout.trim() ? JSON.parse(stdout) : [];
  const testFileCache = new Map();
  for (const match of matches) {
    const filePath = match.file.replace(/\\/g, "/");
    if (!isTestRustFile(repoRoot, filePath, testFileCache)) continue;
    const member = memberForFile(filePath, graph.members);
    const segMap = member && byCrate.get(member.name);
    if (!segMap) continue;
    const val = unquoteRustString(match.text);
    const segment = val?.split("/")[0];
    const bases = segment && segMap.get(segment);
    if (!bases) continue;
    const isRuleOnly = match.ruleId === "dynamic-rule-fixture-child";
    for (const base of bases) {
      if (isRuleOnly !== (base === "test-cases/rules/")) continue;
      const resolved = resolveRepoRelative(base, val);
      if (resolved && resolved.startsWith(base)) {
        recordDynamicChildPath(repoRoot, exactOwners, prefixOwners, resolved, member.name);
      }
    }
  }
}

function ensureDynamicResolved(index, filePath) {
  if (index.dynamicResolved || !index.dynamicBases || index.dynamicBases.size === 0) return;
  let underDynamicBase = false;
  for (const base of index.dynamicBases.keys()) {
    if (filePath.startsWith(base)) {
      underDynamicBase = true;
      break;
    }
  }
  if (!underDynamicBase) return;
  attributeDynamicContainerChildren(index);
  index.dynamicResolved = true;
}

function needlesForPaths(targetPaths) {
  if (!Array.isArray(targetPaths) || targetPaths.length === 0) return null;
  const needles = new Set();
  for (const filePath of targetPaths) {
    // A parent #[path] names the entry file, never its nested module basenames.
    if (filePath.endsWith(".rs")) needles.add("#[path");
    const base = path.posix.basename(filePath);
    if (base) needles.add(base.endsWith(".snap") ? base.slice(0, -5) : base);
    if (filePath.startsWith("fixtures/") || filePath.startsWith("test-cases/")) {
      const parts = filePath.split("/");
      needles.add(`../${parts[0]}`);
      if (parts.length >= 2) needles.add(`${parts[0]}/${parts[1]}`);
      if (parts.length >= 3) needles.add(parts[2]);
      if (filePath.startsWith("test-cases/rules/")) needles.add("const RULE_ID");
    }
  }
  return needles.size > 0 && needles.size <= 120 ? [...needles].sort() : null;
}

function findCandidateRustFiles(repoRoot, memberDirs, targetPaths) {
  const needles = needlesForPaths(targetPaths);
  if (!needles) return { targets: memberDirs, candidateFiles: null };
  const args = [
    "grep",
    "--untracked",
    "-z",
    "-l",
    "-F",
    ...needles.flatMap((needle) => ["-e", needle]),
    "--",
    ...memberDirs.map((dir) => `:(glob)${dir}/**/*.rs`),
  ];
  try {
    const stdout = execFileSync("git", args, {
      cwd: repoRoot,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024,
      timeout: 15_000,
    });
    const files = stdout
      .split("\0")
      .filter(Boolean)
      .map((file) => file.replace(/\\/g, "/"));
    return { targets: files, candidateFiles: files };
  } catch (error) {
    if (error.status === 1) return { targets: [], candidateFiles: [] };
    return { targets: memberDirs, candidateFiles: null };
  }
}

function bareRootCategoriesForPaths(targetPaths) {
  const categories = new Set();
  for (const filePath of targetPaths ?? []) {
    if (!filePath.startsWith("fixtures/") && !filePath.startsWith("test-cases/")) continue;
    const category = filePath.split("/")[1];
    if (category) categories.add(category);
  }
  return [...categories].sort();
}

function findBareRootCandidateFiles(repoRoot, crateDirs, targetPaths, candidateFiles) {
  const categories = bareRootCategoriesForPaths(targetPaths);
  if (categories.length === 0 || crateDirs.length === 0) return candidateFiles ?? [];
  const args = [
    "grep",
    "--untracked",
    "-z",
    "-l",
    "-F",
    ...categories.flatMap((category) => ["-e", category]),
    "--",
    ...crateDirs.map((dir) => `:(glob)${dir}/**/*.rs`),
  ];
  try {
    const stdout = execFileSync("git", args, {
      cwd: repoRoot,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024,
      timeout: 15_000,
    });
    const files = stdout
      .split("\0")
      .filter(Boolean)
      .map((file) => file.replace(/\\/g, "/"));
    return [...new Set([...(candidateFiles ?? []), ...files])];
  } catch (error) {
    if (error.status === 1) return candidateFiles ?? [];
    return crateDirs;
  }
}

function recordOwnerPath(ctx, resolved, crate, { compile = false } = {}) {
  if (!resolved || isWorkspaceWide(resolved) || /[\s*$:<>|?]/.test(resolved)) return;
  let stat = null;
  try {
    stat = fs.statSync(path.join(ctx.repoRoot, resolved));
  } catch {
    // Missing files are still recorded for compile-time includes so deletions trigger Clippy.
  }
  if (compile) {
    addOwner(ctx.exactOwners, resolved, crate);
    const target = memberForFile(resolved, ctx.members);
    if (target) addOwner(ctx.exactOwners, resolved, target.name);
  } else if (stat?.isDirectory() || resolved.endsWith("/")) {
    addOwner(ctx.prefixOwners, resolved.endsWith("/") ? resolved : `${resolved}/`, crate);
  } else if (stat?.isFile()) {
    addOwner(ctx.exactOwners, resolved, crate);
  } else {
    // Keep deleted literal fixture references in both maps so deleting a file inside another
    // crate's owned directory still selects the crate whose test reads the deleted path.
    addOwner(ctx.exactOwners, resolved, crate);
    addOwner(ctx.prefixOwners, `${resolved}/`, crate);
    return;
  }
  const ruleDir = /^(test-cases\/rules\/[^/]+)\//.exec(
    resolved.endsWith("/") ? resolved : `${resolved}/`,
  );
  if (ruleDir) addOwner(ctx.prefixOwners, `${ruleDir[1]}/`, crate);
}

function recordFixtureString(ctx, file, member, text) {
  const val = unquoteRustString(text);
  if (!val) return;
  const hasTemplate = val.includes("{");
  const rawPrefix = val.split("{")[0];
  const resolved =
    rawPrefix.startsWith("/") || rawPrefix.startsWith("../")
      ? resolveRepoRelative(member.dir, rawPrefix) ||
        resolveRepoRelative(path.posix.dirname(file), rawPrefix)
      : path.posix.normalize(rawPrefix);
  if (!isOutsideMember(resolved, member)) return;
  if (!resolved.startsWith("fixtures/") && !resolved.startsWith("test-cases/")) return;
  if (resolved.replace(/\/$/, "").split("/").length < 2) return;
  if (!hasTemplate) {
    recordOwnerPath(ctx, resolved, member.name);
    return;
  }
  const dir = resolved.endsWith("/") ? resolved : `${path.posix.dirname(resolved)}/`;
  if (dir.replace(/\/$/, "").split("/").length >= 2) recordOwnerPath(ctx, dir, member.name);
}

function recordBareFixtureRoot(ctx, file, member, text) {
  const val = unquoteRustString(text);
  const resolved =
    resolveRepoRelative(member.dir, val) || resolveRepoRelative(path.posix.dirname(file), val);
  const root = resolved?.replace(/\/+$/, "");
  if ((root !== "fixtures" && root !== "test-cases") || !isOutsideMember(root, member)) return;
  let entry = ctx.bareRootFiles.get(file);
  if (!entry) {
    entry = { member, roots: new Set() };
    ctx.bareRootFiles.set(file, entry);
  }
  entry.roots.add(`${root}/`);
}

function collectRootCategories(repoRoot, exactOwners, prefixOwners) {
  const byRoot = new Map();
  for (const root of ["fixtures/", "test-cases/"]) {
    const categories = new Set();
    try {
      for (const entry of fs.readdirSync(path.join(repoRoot, root), { withFileTypes: true })) {
        if (entry.isDirectory()) categories.add(entry.name);
      }
    } catch {
      // Fixtures or test-cases root may be absent in minimal workspaces.
    }
    for (const map of [exactOwners, prefixOwners]) {
      for (const key of map.keys()) {
        if (!key.startsWith(root)) continue;
        const seg = key.slice(root.length).split("/")[0];
        if (seg) categories.add(seg);
      }
    }
    byRoot.set(root, categories);
  }
  return byRoot;
}

function bareRootCandidateFromMatch(match) {
  if (match.ruleId === "bare-root-relative") return unquoteRustString(match.text);
  if (match.ruleId === "bare-root-call-pair") {
    const cat = unquoteRustString(match.metaVariables?.single?.CAT?.text);
    const sub = unquoteRustString(match.metaVariables?.single?.SUB?.text);
    return cat && sub ? `${cat}/${sub}` : null;
  }
  const first = unquoteRustString(match.metaVariables?.single?.FIRST?.text);
  const second = unquoteRustString(match.metaVariables?.single?.SECOND?.text);
  if (!first || !second) return null;
  return /(?:^|\/)(?:fixtures|test-cases)\/?$/.test(first) ? `${second}/` : `${first}/${second}`;
}

function resolveBareRootTarget(root, rawCandidate) {
  const hasTemplate = rawCandidate.includes("{");
  const rawPrefix = rawCandidate.split("{")[0];
  const resolved = resolveRepoRelative(root, rawPrefix);
  if (!resolved || !resolved.startsWith(root)) return null;
  const target = hasTemplate
    ? resolved.endsWith("/")
      ? resolved
      : `${path.posix.dirname(resolved)}/`
    : resolved;
  return target.replace(/\/$/, "").split("/").length >= 2 ? target : null;
}

function recordBareRootCandidate(ctx, entry, rawCandidate, categoriesByRoot) {
  if (!rawCandidate) return;
  const matched = [];
  for (const root of entry.roots) {
    const target = resolveBareRootTarget(root, rawCandidate);
    if (!target) continue;
    const category = target.slice(root.length).split("/")[0];
    if (!categoriesByRoot.get(root)?.has(category)) continue;
    matched.push(target);
  }
  if (matched.length === 0) return;
  for (const target of matched) {
    if (fs.existsSync(path.join(ctx.repoRoot, target))) {
      recordOwnerPath(ctx, target, entry.member.name);
    } else {
      addOwner(ctx.deferredBareOwners, target, entry.member.name);
    }
  }
}

function groupBareFixtureRootsByCrate(bareRootFiles) {
  const byCrate = new Map();
  for (const entry of bareRootFiles.values()) {
    let group = byCrate.get(entry.member.name);
    if (!group) {
      group = { member: entry.member, roots: new Set() };
      byCrate.set(entry.member.name, group);
    }
    for (const root of entry.roots) group.roots.add(root);
  }
  return byCrate;
}

function resolveBareFixtureRoots(ctx) {
  if (ctx.bareRootFiles.size === 0) return;
  const categoriesByRoot = collectRootCategories(ctx.repoRoot, ctx.exactOwners, ctx.prefixOwners);
  const byCrate = groupBareFixtureRootsByCrate(ctx.bareRootFiles);
  const crateDirs = new Map([...byCrate.values()].map(({ member }) => [member.name, member.dir]));
  const targets = ctx.candidateFiles
    ? findBareRootCandidateFiles(
        ctx.repoRoot,
        [...crateDirs.values()],
        ctx.targetPaths,
        ctx.candidateFiles,
      ).filter((file) => {
        const member = memberForFile(file, ctx.members);
        return member && crateDirs.has(member.name);
      })
    : [...new Set(crateDirs.values())];
  if (targets.length === 0) return;
  const stdout = execFileSync(
    "ast-grep",
    ["scan", "--inline-rules", BARE_ROOT_CHILD_RULES, "--json=compact", ...targets],
    {
      cwd: ctx.repoRoot,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024,
      timeout: 30_000,
    },
  );
  const matches = stdout.trim() ? JSON.parse(stdout) : [];
  for (const match of matches) {
    const file = match.file.replace(/\\/g, "/");
    const member = memberForFile(file, ctx.members);
    const entry = member && byCrate.get(member.name);
    if (!entry) continue;
    recordBareRootCandidate(ctx, entry, bareRootCandidateFromMatch(match), categoriesByRoot);
  }
}

const MODULE_RULES = `id: module
language: rust
rule:
  kind: mod_item
  has:
    field: name
    pattern: $NAME
  any:
    - follows:
        kind: attribute_item
        has:
          kind: attribute
          all:
            - has:
                kind: identifier
                regex: "^path$"
            - has:
                kind: string_literal
                pattern: $VAL
        stopBy:
          not:
            kind: attribute_item
    - kind: mod_item
---
id: conditional-path
language: rust
rule:
  kind: string_literal
  follows:
    regex: '^=$'
    follows:
      kind: identifier
      regex: '^path$'
  inside:
    kind: attribute_item
    stopBy: end
    has:
      kind: attribute
      has:
        kind: identifier
        regex: '^cfg_attr$'
    precedes:
      kind: mod_item
      pattern: $MOD
      stopBy:
        not:
          kind: attribute_item`;

// Parse only files reached by a cross-crate #[path], in batches by depth.
// Explicit paths reset the module directory. Ordinary foo.rs and foo/mod.rs
// both resolve their children under foo/.
function recordNestedModules(ctx) {
  const seen = new Set();
  while (ctx.modules.length) {
    const batch = ctx.modules.splice(0).filter(({ file, dir, owner }) => {
      const key = JSON.stringify([file, dir, owner]);
      if (seen.has(key) || !fs.existsSync(path.join(ctx.repoRoot, file))) return false;
      seen.add(key);
      return true;
    });
    if (!batch.length) break;
    const files = [...new Set(batch.map(({ file }) => file))];
    const stdout = execFileSync(
      "ast-grep",
      ["scan", "--inline-rules", MODULE_RULES, "--json=compact", ...files],
      { cwd: ctx.repoRoot, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, timeout: 30_000 },
    );
    const matches = Map.groupBy(JSON.parse(stdout || "[]"), (m) => m.file.replaceAll("\\", "/"));
    for (const entry of batch) {
      enqueueChildren(ctx, entry, matches.get(entry.file) ?? []);
    }
  }
}

function enqueueChildren(ctx, entry, items) {
  const parents = [];
  // CI must cover both outcomes of cfg_attr, including multiple alternatives.
  const conditional = Map.groupBy(
    items.filter((m) => m.ruleId === "conditional-path"),
    (m) => m.metaVariables.single.MOD.range.byteOffset.start,
  );
  items.sort((a, b) => a.range.byteOffset.start - b.range.byteOffset.start);
  for (const item of items) {
    if (item.ruleId !== "module") continue;
    while (parents.length && !isWithinRange(item, parents.at(-1).item)) parents.pop();
    const { NAME, VAL } = item.metaVariables.single;
    const name = NAME.text.replace(/^r#/, "");
    const overrides = conditional.get(item.range.byteOffset.start) ?? [];
    const dirs = new Set();
    for (const attr of [VAL, ...overrides]) {
      // Outside inline modules, explicit paths are relative to the source file,
      // whereas ordinary children of foo.rs live under foo/.
      const roots = parents.at(-1)?.dirs ?? [attr ? path.posix.dirname(entry.file) : entry.dir];
      for (const dir of roots) {
        const base = resolveRepoRelative(dir, attr ? unquoteRustString(attr.text) : name);
        if (!base) continue;
        if (!item.text.endsWith(";")) {
          dirs.add(base);
          continue;
        }
        for (const file of attr ? [base] : [`${base}.rs`, `${base}/mod.rs`]) {
          recordOwnerPath(ctx, file, entry.owner, { compile: true });
          ctx.modules.push({
            file,
            dir: attr ? path.posix.dirname(file) : base,
            owner: entry.owner,
          });
        }
      }
    }
    if (dirs.size) parents.push({ item, dirs });
  }
}

function handleAstMatch(ctx, match) {
  const file = match.file.replace(/\\/g, "/");
  const member = memberForFile(file, ctx.members);
  if (!member) return;

  if (match.ruleId === "include-literal" || match.ruleId === "path-attr") {
    const raw = match.metaVariables?.single?.LIT?.text ?? match.metaVariables?.single?.VAL?.text;
    const resolved = resolveRepoRelative(path.posix.dirname(file), unquoteRustString(raw));
    if (resolved) {
      recordOwnerPath(ctx, resolved, member.name, { compile: true });
      if (match.ruleId === "path-attr" && isOutsideMember(resolved, member)) {
        ctx.modules.push({ file: resolved, dir: path.posix.dirname(resolved), owner: member.name });
      }
    }
  } else if (match.ruleId === "include-manifest-concat") {
    const lit = unquoteRustString(match.metaVariables?.single?.LIT?.text);
    const resolved = resolveRepoRelative(member.dir, lit);
    if (resolved) {
      recordOwnerPath(ctx, resolved, member.name, { compile: true });
    }
  } else if (match.ruleId === "rule-id-const" || match.ruleId === "actions-rule-id") {
    const val = unquoteRustString(match.metaVariables?.single?.VAL?.text);
    if (val && /^[a-z0-9-]+$/.test(val)) {
      // The engine declares these IDs, but the rule crate runs their fixtures.
      const owner = match.ruleId === "actions-rule-id" ? "no-mistakes-rules-actions" : member.name;
      addOwner(ctx.ruleIdOwners, val, owner);
    }
  } else if (match.ruleId === "fixture-string") {
    recordFixtureString(ctx, file, member, match.text);
  } else if (match.ruleId === "bare-fixture-root") {
    recordBareFixtureRoot(ctx, file, member, match.text);
  }
}

function recordRuleIdOwners(ctx) {
  for (const [val, owners] of ctx.ruleIdOwners) {
    // Host stubs in `no-mistakes-core` redeclare `RULE_ID` for rules owned by a
    // dedicated `no-mistakes-rules-*` crate. Core tests that genuinely read a
    // rule fixture still match `fixture-string` and retain `no-mistakes-core`.
    const hasRuleCrate = [...owners].some((owner) => owner.startsWith("no-mistakes-rules-"));
    for (const owner of owners) {
      if (hasRuleCrate && owner === "no-mistakes-core") continue;
      addOwner(ctx.prefixOwners, `test-cases/rules/${val}/`, owner);
    }
  }
}

function derivePathOwners(repoRoot, graph, expandReverseDeps, { targetPaths } = {}) {
  const exactOwners = new Map();
  const prefixOwners = new Map();
  const snapshotOwners = new Map();
  const dynamicBases = new Map();
  const memberDirs = graph.members
    .map(({ dir }) => dir)
    .filter((dir) => fs.existsSync(path.join(repoRoot, dir)));
  if (memberDirs.length === 0) return { exactOwners, prefixOwners, snapshotOwners };

  const { targets, candidateFiles } = findCandidateRustFiles(repoRoot, memberDirs, targetPaths);
  if (targets.length === 0) return { exactOwners, prefixOwners, snapshotOwners };

  const stdout = execFileSync(
    "ast-grep",
    ["scan", "--inline-rules", RUST_OWNER_RULES, "--json=compact", ...targets],
    {
      cwd: repoRoot,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024,
      timeout: 30_000,
    },
  );
  const matches = stdout.trim() ? JSON.parse(stdout) : [];
  const ctx = {
    repoRoot,
    members: graph.members,
    exactOwners,
    prefixOwners,
    ruleIdOwners: new Map(),
    modules: [],
    bareRootFiles: new Map(),
    candidateFiles,
    targetPaths,
    deferredBareOwners: new Map(),
  };
  for (const match of matches) handleAstMatch(ctx, match);
  recordRuleIdOwners(ctx);
  recordNestedModules(ctx);
  resolveBareFixtureRoots(ctx);
  collectInstaSnapshots(matches, graph.members, snapshotOwners);
  pruneSharedContainers(exactOwners, prefixOwners, dynamicBases, graph, expandReverseDeps);
  for (const [target, crates] of ctx.deferredBareOwners) {
    for (const crate of crates) {
      addOwner(exactOwners, target, crate);
      addOwner(prefixOwners, target.endsWith("/") ? target : `${target}/`, crate);
    }
  }
  return {
    repoRoot,
    graph,
    expandReverseDeps,
    candidateFiles,
    dynamicBases,
    dynamicResolved: false,
    exactOwners,
    prefixOwners,
    snapshotOwners,
  };
}

function snapshotOwnersFromIndex(index, filePath) {
  const owners = index?.snapshotOwners?.get(filePath);
  return owners ? [...owners].sort() : [];
}

function extraOwnersFromIndex(index, filePath) {
  if (!index) return [];
  ensureDynamicResolved(index, filePath);
  const snapshot = index.snapshotOwners.get(filePath);
  if (snapshot && snapshot.size > 0) {
    const combined = new Set(snapshot);
    const exact = index.exactOwners.get(filePath);
    if (exact) {
      for (const crate of exact) combined.add(crate);
    }
    return [...combined].sort();
  }

  const owners = new Set();
  const exact = index.exactOwners.get(filePath);
  if (exact) {
    for (const crate of exact) owners.add(crate);
  }
  let slash = filePath.indexOf("/");
  while (slash !== -1) {
    const crates = index.prefixOwners.get(filePath.slice(0, slash + 1));
    if (crates) {
      for (const crate of crates) owners.add(crate);
    }
    slash = filePath.indexOf("/", slash + 1);
  }
  return [...owners].sort();
}

export { derivePathOwners, extraOwnersFromIndex, isWorkspaceWide, snapshotOwnersFromIndex };
