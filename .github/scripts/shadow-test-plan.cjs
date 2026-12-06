const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const { createRequire } = require("node:module");
const path = require("node:path");
const vm = require("node:vm");

const SKIP_DIRS = new Set([".git", "node_modules", "target", "coverage", ".vitest", "dist"]);
const DEFAULT_CLI_BIN = "target/debug/no-mistakes";
const DEFAULT_OUT_DIR = "target/shadow-test-plan";
const DEFAULT_TIMEOUT_SECONDS = 90;
const MAX_BUFFER = 64 * 1024 * 1024;
const MAX_MD_ITEMS = 40;

const CLI_FLAGS = {
  "--base": ["baseSha", String],
  "--head": ["headSha", String],
  "--cli": ["cliBin", String],
  "--out-dir": ["outDir", String],
  "--root": ["root", String],
  "--timeout": ["timeoutSeconds", Number],
};

function parseTimings(stderr) {
  const timings = {};
  for (const line of String(stderr || "").split(/\r?\n/)) {
    const match = line.match(/^\[timing\]\s+([^:]+):\s+([0-9]+(?:\.[0-9]+)?)ms\s*$/);
    if (match) timings[match[1]] = Number(match[2]);
  }
  return timings;
}

function escapeRegexChars(text) {
  return text.replace(/[.+^$|()[\]\\]/g, "\\$&");
}

function consumeGlobStar(pattern, index) {
  if (pattern[index + 1] !== "*") return { fragment: "[^/]*", nextIndex: index };
  if (pattern[index + 2] === "/") return { fragment: "(?:[^/]+/)*", nextIndex: index + 2 };
  return { fragment: ".*", nextIndex: index + 1 };
}

function consumeBraceGroup(pattern, index) {
  const end = pattern.indexOf("}", index + 1);
  if (end === -1) return { fragment: "\\{", nextIndex: index };
  const parts = pattern
    .slice(index + 1, end)
    .split(",")
    .map(escapeRegexChars);
  return { fragment: `(?:${parts.join("|")})`, nextIndex: end };
}

function globToRegExp(pattern) {
  const normalized = pattern.replace(/\\/g, "/").replace(/^\.\//, "");
  let regex = "^";
  for (let i = 0; i < normalized.length; i += 1) {
    const ch = normalized[i];
    if (ch === "*") {
      const step = consumeGlobStar(normalized, i);
      regex += step.fragment;
      i = step.nextIndex;
    } else if (ch === "?") {
      regex += "[^/]";
    } else if (ch === "{") {
      const step = consumeBraceGroup(normalized, i);
      regex += step.fragment;
      i = step.nextIndex;
    } else {
      regex += escapeRegexChars(ch);
    }
  }
  return new RegExp(`${regex}$`);
}

function isStringArray(value) {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}

function loadVitestConfig(root) {
  const resolvedRoot = path.resolve(root);
  const configPath = path.join(resolvedRoot, "vitest.config.js");
  if (!fs.existsSync(configPath)) {
    return {
      include: [],
      exclude: [],
      missing: true,
      unrecognizedInclude: false,
      reason: "vitest.config.js not found",
    };
  }
  const mod = { exports: {} };
  try {
    const source = fs.readFileSync(configPath, "utf8");
    const localRequire = createRequire(configPath);
    const sandboxRequire = (id) =>
      id === "vitest/config" ? { defineConfig: (cfg) => cfg } : localRequire(id);
    vm.runInNewContext(
      source,
      {
        require: sandboxRequire,
        module: mod,
        exports: mod.exports,
        process,
        __dirname: resolvedRoot,
        __filename: configPath,
        Buffer,
        URL,
        console,
      },
      { filename: configPath },
    );
  } catch (err) {
    return {
      include: [],
      exclude: [],
      missing: false,
      unrecognizedInclude: true,
      reason: `failed to load vitest.config.js: ${err.message}`,
    };
  }
  const testCfg = mod.exports?.test ?? mod.exports?.default?.test ?? {};
  if (!isStringArray(testCfg.include) || testCfg.include.length === 0) {
    return {
      include: [],
      exclude: [],
      missing: false,
      unrecognizedInclude: true,
      reason: "vitest.config.js test.include is missing or not a non-empty string array",
    };
  }
  if (testCfg.exclude !== undefined && !isStringArray(testCfg.exclude)) {
    return {
      include: [],
      exclude: [],
      missing: false,
      unrecognizedInclude: true,
      reason: "vitest.config.js test.exclude is not a string array",
    };
  }
  return {
    include: testCfg.include,
    exclude: testCfg.exclude ?? [],
    missing: false,
    unrecognizedInclude: false,
    reason: null,
  };
}

function walkFiles(dir, relBase, out) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const rel = relBase ? `${relBase}/${entry.name}` : entry.name;
    if (entry.isDirectory() && !SKIP_DIRS.has(entry.name)) {
      walkFiles(path.join(dir, entry.name), rel, out);
    } else if (entry.isFile()) {
      out.push(rel);
    }
  }
}

function discoverVitestFiles(root) {
  const resolvedRoot = path.resolve(root);
  const config = loadVitestConfig(resolvedRoot);
  if (config.reason) {
    return {
      status: "could-not-analyse",
      files: [],
      configMissing: config.missing,
      unrecognizedInclude: config.unrecognizedInclude,
      reason: config.reason,
    };
  }
  const includeMatchers = config.include.map(globToRegExp);
  const excludeMatchers = config.exclude.map(globToRegExp);
  const allFiles = [];
  walkFiles(resolvedRoot, "", allFiles);
  const files = allFiles.filter(
    (rel) =>
      includeMatchers.some((re) => re.test(rel)) && !excludeMatchers.some((re) => re.test(rel)),
  );
  const sortedFiles = [...new Set(files)].sort();
  if (sortedFiles.length === 0) {
    return {
      status: "could-not-analyse",
      files: [],
      configMissing: false,
      unrecognizedInclude: false,
      reason: "vitest.config.js test.include matched 0 files",
    };
  }
  return {
    status: "ok",
    files: sortedFiles,
    configMissing: false,
    unrecognizedInclude: false,
    reason: null,
  };
}

function formatCommandError({ spawnError, status, signal, parseError }) {
  if (spawnError) return spawnError.message;
  if (status !== 0) {
    const sig = signal ? ` (signal ${signal})` : "";
    const jsonNote = parseError ? `; invalid JSON: ${parseError}` : "";
    return `Exited with code ${status}${sig}${jsonNote}`;
  }
  return parseError ? `Invalid JSON stdout: ${parseError}` : "Empty stdout from planner";
}

function parseJsonStdout(stdout) {
  if (!stdout.trim()) return { data: null, parseError: null };
  try {
    return { data: JSON.parse(stdout), parseError: null };
  } catch (err) {
    return { data: null, parseError: err.message };
  }
}

function runPlannerCommand({ cliBin, args, cwd, spawnSyncFn = spawnSync }) {
  const started = Date.now();
  const res = spawnSyncFn(cliBin, args, { cwd, encoding: "utf8", maxBuffer: MAX_BUFFER });
  const wallMs = Date.now() - started;
  if (res.error?.code === "ENOENT") throw new Error(`no-mistakes CLI binary not found: ${cliBin}`);
  const stdout = res.stdout || "";
  const stderr = res.stderr || "";
  const { data, parseError } = parseJsonStdout(stdout);
  const ok = !res.error && res.status === 0 && parseError === null && data !== null;
  const error = ok
    ? null
    : formatCommandError({
        spawnError: res.error,
        status: res.status,
        signal: res.signal,
        parseError,
      });
  return {
    ok,
    exitCode: res.status ?? null,
    signal: res.signal ?? null,
    error,
    data,
    rawStdout: stdout,
    stderr,
    timingsMs: parseTimings(stderr),
    wallMs,
  };
}

function asArray(value) {
  return Array.isArray(value) ? value : [];
}

function buildImpactedChecksSummary(impacted) {
  const checks = asArray(impacted.data?.checks);
  const warnings = asArray(impacted.data?.warnings);
  return {
    ok: impacted.ok,
    exitCode: impacted.exitCode,
    signal: impacted.signal,
    error: impacted.error,
    checksCount: checks.length,
    checks: checks.map((c) => ({
      name: c.name,
      kind: c.kind,
      command: c.command,
      filesCount: c.files?.length ?? 0,
    })),
    fallbackTriggered: Boolean(impacted.data?.fallback_triggered),
    warningsCount: warnings.length,
    warnings,
    emptyResult: impacted.data?.empty_result ?? null,
    timingsMs: impacted.timingsMs,
    wallMs: impacted.wallMs,
    stderr: impacted.stderr,
  };
}

function buildVitestPlanSummary(vitest, vitestInventory) {
  const selectedTests = asArray(vitest.data?.selected_tests);
  const selectedFiles = selectedTests.map((entry) => entry.test_file);
  const warnings = asArray(vitest.data?.warnings);
  const incomplete = asArray(vitest.data?.incomplete);
  const inventoryAvailable = vitestInventory.status === "ok" && vitestInventory.files.length > 0;
  const totalVitestFilesCount = inventoryAvailable ? vitestInventory.files.length : null;
  const selectedFraction = inventoryAvailable
    ? Number((selectedFiles.length / totalVitestFilesCount).toFixed(4))
    : null;
  return {
    ok: vitest.ok,
    exitCode: vitest.exitCode,
    signal: vitest.signal,
    error: vitest.error,
    selectedFilesCount: selectedFiles.length,
    totalVitestFilesCount,
    selectedFraction,
    vitestInventoryStatus: inventoryAvailable ? "ok" : "could-not-analyse",
    vitestInventoryUnavailableReason: inventoryAvailable
      ? null
      : vitestInventory.reason || "vitest inventory unavailable",
    vitestConfigMissing: Boolean(vitestInventory.configMissing),
    vitestUnrecognizedInclude: Boolean(vitestInventory.unrecognizedInclude),
    selectedFiles,
    executionTargetsCount: asArray(vitest.data?.execution_targets).length,
    fallbackTriggered: Boolean(vitest.data?.fallback_triggered),
    fallbackReason: vitest.data?.fallback_reason ?? null,
    incompleteCount: incomplete.length,
    incomplete,
    warningsCount: warnings.length,
    warnings,
    timingsMs: vitest.timingsMs,
    wallMs: vitest.wallMs,
    stderr: vitest.stderr,
  };
}

function buildSummary({ baseSha, headSha, cliBin, impacted, vitest, vitestInventory }) {
  const changedFiles = vitest.data?.changed_files ?? impacted.data?.changed_files ?? [];
  return {
    schemaVersion: 1,
    baseSha,
    headSha,
    cliBin,
    changedFilesCount: changedFiles.length,
    changedFiles,
    impactedChecks: buildImpactedChecksSummary(impacted),
    vitestPlan: buildVitestPlanSummary(vitest, vitestInventory),
  };
}

function fmtMs(value) {
  return typeof value === "number" ? `${value.toFixed(2)} ms` : "-";
}

function appendCappedList(lines, heading, emptyLine, items, formatRow) {
  lines.push("", heading, "");
  if (items.length === 0) lines.push(emptyLine);
  for (const item of items.slice(0, MAX_MD_ITEMS)) lines.push(formatRow(item));
  if (items.length > MAX_MD_ITEMS) lines.push(`- ... and ${items.length - MAX_MD_ITEMS} more`);
}

function appendPlannerErrorsSection(lines, ic, vp) {
  const errors = [
    ["impacted-checks", ic],
    ["tests plan vitest", vp],
  ].filter(([, item]) => !item.ok);
  if (errors.length === 0) return;
  lines.push("", "### Planner errors", "");
  for (const [label, item] of errors) {
    lines.push(`- \`${label}\`: ${item.error}`);
    if (item.stderr.trim()) lines.push(`  - stderr: \`${item.stderr.trim().slice(0, 400)}\``);
  }
}

function formatSelectedVitestRow(row) {
  const vias =
    [...new Set((row.reasons || []).flatMap((r) => r.via || []))].join(", ") || "unknown";
  return `- \`${row.test_file}\` (${row.confidence}, via: \`${vias}\`)`;
}

function formatVitestSelectionBullet(vp) {
  if (vp.vitestInventoryStatus === "could-not-analyse" || vp.totalVitestFilesCount === null) {
    const reason = vp.vitestInventoryUnavailableReason || "unknown reason";
    return `- **Vitest selection:** \`${vp.selectedFilesCount}\` selected (could-not-analyse — Vitest inventory unavailable: ${reason})`;
  }
  const pct = vp.selectedFraction === null ? "n/a" : `${(vp.selectedFraction * 100).toFixed(1)}%`;
  return `- **Vitest selection:** \`${vp.selectedFilesCount} / ${vp.totalVitestFilesCount}\` files (${pct})`;
}

function formatVitestSectionHeading(vp) {
  if (vp.vitestInventoryStatus === "could-not-analyse" || vp.totalVitestFilesCount === null) {
    return `### Selected Vitest files (${vp.selectedFilesCount}; could-not-analyse — Vitest inventory unavailable)`;
  }
  return `### Selected Vitest files (${vp.selectedFilesCount} / ${vp.totalVitestFilesCount})`;
}

function renderMarkdown(summary, vitestData) {
  const { impactedChecks: ic, vitestPlan: vp } = summary;
  const lines = [
    "## Shadow test planning",
    "",
    `- **Range:** \`${summary.baseSha}...${summary.headSha}\``,
    `- **Changed files:** \`${summary.changedFilesCount}\``,
    formatVitestSelectionBullet(vp),
    `- **Impacted checks selected:** \`${ic.checksCount}\``,
    `- **Fallback triggered:** \`impacted-checks=${ic.fallbackTriggered}\`, \`tests plan vitest=${vp.fallbackTriggered}\`${vp.fallbackReason ? ` (${vp.fallbackReason})` : ""}`,
    `- **Incomplete markers:** \`${vp.incompleteCount}\``,
    `- **Warnings:** \`impacted-checks=${ic.warningsCount}\`, \`tests plan vitest=${vp.warningsCount}\``,
    "",
    "### Timings",
    "",
    "| Command | Status | Wall | Reported `total` | `prepare` | `graph` | `select.vitest` |",
    "| --- | --- | ---: | ---: | ---: | ---: | ---: |",
    `| \`impacted-checks\` | ${ic.ok ? "ok" : `error (${ic.exitCode})`} | ${ic.wallMs} ms | ${fmtMs(ic.timingsMs.total)} | ${fmtMs(ic.timingsMs.prepare)} | ${fmtMs(ic.timingsMs.graph)} | ${fmtMs(ic.timingsMs["select.vitest"])} |`,
    `| \`tests plan vitest\` | ${vp.ok ? "ok" : `error (${vp.exitCode})`} | ${vp.wallMs} ms | ${fmtMs(vp.timingsMs.total)} | - | - | - |`,
  ];
  appendPlannerErrorsSection(lines, ic, vp);
  appendCappedList(
    lines,
    "### Impacted checks",
    "- (none)",
    ic.checks,
    (c) => `- \`${c.name}\` (\`${c.kind}\`, ${c.filesCount} file(s)): \`${c.command.join(" ")}\``,
  );
  appendCappedList(
    lines,
    formatVitestSectionHeading(vp),
    "- (none)",
    asArray(vitestData?.selected_tests),
    formatSelectedVitestRow,
  );
  if (vp.incompleteCount > 0) {
    lines.push("", "### Incomplete", "");
    for (const item of vp.incomplete) {
      lines.push(`- \`${item.kind}\`: ${(item.files || []).join(", ")}`);
    }
  }
  const allWarnings = [
    ...ic.warnings.map((w) => ["impacted-checks", w]),
    ...vp.warnings.map((w) => ["tests plan vitest", w]),
  ];
  if (allWarnings.length > 0) {
    appendCappedList(
      lines,
      "### Warnings",
      "- (none)",
      allWarnings,
      ([src, w]) => `- \`${src}\` [\`${w.type}\`]: ${w.message}`,
    );
  }
  return `${lines.join("\n")}\n`;
}

function artifactPayload(result) {
  if (result.data !== null) return `${JSON.stringify(result.data, null, 2)}\n`;
  return `${JSON.stringify({ ok: false, exitCode: result.exitCode, signal: result.signal, error: result.error, stderr: result.stderr, rawStdout: result.rawStdout }, null, 2)}\n`;
}

function resolveCliPath(root, cliBin) {
  return cliBin.includes("/") || cliBin.includes("\\") ? path.resolve(root, cliBin) : cliBin;
}

function runShadowPlan(options = {}) {
  const root = path.resolve(options.root || process.cwd());
  const baseSha = options.baseSha ?? process.env.BASE_SHA ?? "";
  const headSha = options.headSha ?? process.env.HEAD_SHA ?? "";
  if (!baseSha || !headSha) throw new Error("shadow-test-plan requires BASE_SHA and HEAD_SHA");
  const cliBin = options.cliBin ?? process.env.NO_MISTAKES_CLI_BIN ?? DEFAULT_CLI_BIN;
  const resolvedCli = resolveCliPath(root, cliBin);
  const outDir = path.resolve(
    root,
    options.outDir ?? process.env.SHADOW_TEST_PLAN_DIR ?? DEFAULT_OUT_DIR,
  );
  const timeoutSeconds = Number(
    options.timeoutSeconds ?? process.env.SHADOW_PLAN_TIMEOUT_SECONDS ?? DEFAULT_TIMEOUT_SECONDS,
  );
  const spawnSyncFn = options.spawnSyncFn || spawnSync;
  const baseArgs = [
    "--root",
    ".",
    "--base",
    baseSha,
    "--head",
    headSha,
    "--format",
    "json",
    "--timings",
    "--timeout",
    String(timeoutSeconds),
  ];
  const impacted = runPlannerCommand({
    cliBin: resolvedCli,
    args: ["impacted-checks", ...baseArgs],
    cwd: root,
    spawnSyncFn,
  });
  const vitest = runPlannerCommand({
    cliBin: resolvedCli,
    args: ["tests", "plan", "vitest", ...baseArgs],
    cwd: root,
    spawnSyncFn,
  });
  const vitestInventory = discoverVitestFiles(root);
  const summary = buildSummary({ baseSha, headSha, cliBin, impacted, vitest, vitestInventory });
  const markdown = renderMarkdown(summary, vitest.data);
  fs.mkdirSync(outDir, { recursive: true });
  fs.writeFileSync(path.join(outDir, "impacted-checks.json"), artifactPayload(impacted));
  fs.writeFileSync(path.join(outDir, "vitest-plan.json"), artifactPayload(vitest));
  fs.writeFileSync(
    path.join(outDir, "shadow-plan-summary.json"),
    `${JSON.stringify(summary, null, 2)}\n`,
  );
  fs.writeFileSync(path.join(outDir, "shadow-plan-summary.md"), markdown);
  const stepSummary = options.stepSummaryPath ?? process.env.GITHUB_STEP_SUMMARY;
  if (stepSummary) fs.appendFileSync(stepSummary, markdown);
  if (!impacted.ok || !vitest.ok) {
    console.warn(
      `shadow-test-plan recorded planner failure: impacted-checks ok=${impacted.ok}, vitest ok=${vitest.ok}`,
    );
  }
  return { summary, markdown, outDir };
}

function parseCliArgs(argv) {
  const opts = {};
  for (let i = 0; i < argv.length; i += 2) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (!flag.startsWith("--") || value === undefined) throw new Error(`Invalid argument: ${flag}`);
    const entry = CLI_FLAGS[flag];
    if (!entry) throw new Error(`Unknown flag: ${flag}`);
    const [key, convert] = entry;
    opts[key] = convert(value);
  }
  return opts;
}

if (require.main === module) {
  const { markdown } = runShadowPlan(parseCliArgs(process.argv.slice(2)));
  process.stdout.write(markdown);
}

module.exports = {
  buildSummary,
  discoverVitestFiles,
  globToRegExp,
  loadVitestConfig,
  parseCliArgs,
  parseTimings,
  renderMarkdown,
  runPlannerCommand,
  runShadowPlan,
};
