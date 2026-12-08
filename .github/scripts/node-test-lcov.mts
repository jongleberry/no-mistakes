import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const DEFAULT_PARTS_DIR = ".coverage-patch/scripts/parts";
const COVERAGE_INCLUDE = ".github/scripts/**/*.mts";
const COVERAGE_EXCLUDES = ["**/*.test.mts", ".github/scripts/fixtures/**"];
const REPO_ROOT = path.resolve(import.meta.dirname, "../..");
const DATA_RECORD_RE = /^(?:DA|BRDA|FN|FNDA):/;
const PART_NAME_RE = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;
const GLOB_META_RE = /[*?[\]{}]/;
const SUITE_TAG_RE = /^\/\/\s*ci-suite:\s*([A-Za-z0-9._-]+)\s*$/m;
const TEST_TAG_RE = /^\/\/\s*ci-tag:\s*([A-Za-z0-9._-]+)\s*$/gm;
const SUITE_HEADER_BYTES = 512;

function validatePartName(part) {
  if (!part || !PART_NAME_RE.test(part) || part.includes("..")) {
    throw new Error(`Invalid LCOV part name: ${part}`);
  }
  return part;
}

function resolveLcovDir(env = process.env) {
  if (env.NODE_TEST_LCOV_DIR) return env.NODE_TEST_LCOV_DIR;
  return env.GITHUB_EVENT_NAME === "pull_request" ? DEFAULT_PARTS_DIR : null;
}

function buildTestArgs(part, testFiles, lcovDir) {
  if (!lcovDir) return ["--test", ...testFiles];
  return [
    "--test",
    "--experimental-test-coverage",
    `--test-coverage-include=${COVERAGE_INCLUDE}`,
    ...COVERAGE_EXCLUDES.map((pattern) => `--test-coverage-exclude=${pattern}`),
    "--test-reporter=spec",
    "--test-reporter-destination=stdout",
    "--test-reporter=lcov",
    `--test-reporter-destination=${path.join(lcovDir, `${part}.lcov`)}`,
    ...testFiles,
  ];
}

function readHeader(file: string): string {
  const fd = fs.openSync(file, "r");
  try {
    const buffer = Buffer.alloc(SUITE_HEADER_BYTES);
    const bytesRead = fs.readSync(fd, buffer, 0, SUITE_HEADER_BYTES, 0);
    return buffer.toString("utf8", 0, bytesRead);
  } finally {
    fs.closeSync(fd);
  }
}

function readSuiteTag(file: string): string | null {
  const match = readHeader(file).match(SUITE_TAG_RE);
  return match ? match[1] : null;
}

function readTestTags(file: string): string[] {
  return [...readHeader(file).matchAll(TEST_TAG_RE)].map((match) => match[1]);
}

function isFixturePath(file: string): boolean {
  const posix = file.replace(/\\/g, "/");
  return posix.includes("/fixtures/") || posix.startsWith("fixtures/");
}

function resolveTestFiles(
  inputs: string[],
  suite: string | null = null,
  tag: string | null = null,
): string[] {
  const matchesFilter = (file: string, isGlob: boolean) => {
    if (isGlob || suite !== null) {
      if (readSuiteTag(file) !== suite) return false;
    }
    if (tag !== null && !readTestTags(file).includes(tag)) return false;
    return true;
  };
  const selected = new Set<string>();
  for (const input of inputs) {
    if (GLOB_META_RE.test(input)) {
      const includeFixtures = input.replace(/\\/g, "/").includes("fixtures/");
      const matches = fs
        .globSync(input)
        .map((file) => file.replace(/\\/g, "/"))
        .filter((file) => includeFixtures || !isFixturePath(file))
        .sort();
      if (matches.length === 0) throw new Error(`No test files matched: ${input}`);
      for (const file of matches) {
        if (matchesFilter(file, true)) selected.add(file);
      }
      continue;
    }
    if (!fs.existsSync(input)) throw new Error(`Missing test file: ${input}`);
    if (matchesFilter(input, false)) selected.add(input);
  }
  const files = [...selected].sort();
  if (files.length === 0) {
    throw new Error(
      tag
        ? `No test files matched tag: ${tag}`
        : suite
          ? `No test files matched suite: ${suite}`
          : "No test files selected",
    );
  }
  return files;
}

function parseRunArgs(argv: string[]): {
  part: string;
  suite: string | null;
  tag: string | null;
  noLcov: boolean;
  inputs: string[];
} {
  const usage =
    "usage: node-test-lcov.mts run <part> [--suite <name>] [--tag <name>] [--no-lcov] -- <test-files...>";
  const separator = argv.indexOf("--");
  if (separator < 1 || separator === argv.length - 1) throw new Error(usage);
  const part = validatePartName(argv[0]);
  let suite: string | null = null;
  let tag: string | null = null;
  let noLcov = false;
  for (let i = 1; i < separator; ) {
    if (argv[i] === "--no-lcov") {
      noLcov = true;
      i += 1;
    } else if (argv[i] === "--suite" && i + 1 < separator) {
      suite = validatePartName(argv[i + 1]);
      i += 2;
    } else if (argv[i] === "--tag" && i + 1 < separator) {
      tag = validatePartName(argv[i + 1]);
      i += 2;
    } else {
      throw new Error(usage);
    }
  }
  return { part, suite, tag, noLcov, inputs: argv.slice(separator + 1) };
}

function runNodeTests(argv: string[], options: Record<string, any> = {}) {
  const { part, suite, tag, noLcov, inputs } = parseRunArgs(argv);
  const testFiles = resolveTestFiles(inputs, suite, tag);
  const { env = process.env, execPath = process.execPath, spawn = spawnSync } = options;
  const lcovDir = noLcov ? null : resolveLcovDir(env);
  if (lcovDir) fs.mkdirSync(lcovDir, { recursive: true });
  const result = spawn(execPath, buildTestArgs(part, testFiles, lcovDir), {
    env,
    stdio: "inherit",
  });
  if (result.error) throw result.error;
  return { status: result.status, signal: result.signal };
}

function applyChildOutcome(outcome, onSignal = (signal) => process.kill(process.pid, signal)) {
  if (outcome.signal) {
    onSignal(outcome.signal);
    return 1;
  }
  return outcome.status ?? 1;
}

function normalizeWorkspaceRoots(roots) {
  const normalized = new Set();
  for (const root of roots) {
    if (!root) continue;
    const posix = root.replace(/\\/g, "/").replace(/\/+$/, "");
    if (posix) normalized.add(posix);
  }
  return [...normalized].sort((a, b) => b.length - a.length);
}

function stripWorkspacePrefix(posixPath, root) {
  const prefix = `${root}/`;
  if (posixPath.startsWith(prefix)) return posixPath.slice(prefix.length);
  const winPrefix = /^[A-Za-z]:\//;
  if (
    winPrefix.test(posixPath) &&
    winPrefix.test(prefix) &&
    posixPath[0].toLowerCase() === prefix[0].toLowerCase() &&
    posixPath.slice(1).startsWith(prefix.slice(1))
  ) {
    return posixPath.slice(prefix.length);
  }
  return null;
}

function normalizeSourcePath(rawPath, workspaceRoots) {
  let value = rawPath;
  if (value.startsWith("file:///")) {
    const winDrive = value.match(/^file:\/\/\/([A-Za-z]:[\\/].*)$/);
    value = winDrive ? winDrive[1] : value.slice("file://".length);
  }
  value = value.replace(/\\/g, "/");
  for (const root of workspaceRoots) {
    const stripped = stripWorkspacePrefix(value, root);
    if (stripped !== null) {
      value = stripped;
      break;
    }
  }
  while (value.startsWith("./")) value = value.slice(2);
  return value;
}

function normalizePartContent(rawText, workspaceRoots) {
  const output = [];
  let hasSf = false;
  let hasNonEmptyScript = false;
  let inScriptRecord = false;
  let currentHasData = false;

  for (const line of rawText.split(/\r?\n/)) {
    if (line.startsWith("SF:")) {
      hasSf = true;
      const normalized = normalizeSourcePath(line.slice(3), workspaceRoots);
      inScriptRecord = normalized.startsWith(".github/scripts/");
      currentHasData = false;
      output.push(`SF:${normalized}`);
    } else if (line === "end_of_record") {
      if (inScriptRecord && currentHasData) hasNonEmptyScript = true;
      inScriptRecord = false;
      currentHasData = false;
      output.push(line);
    } else {
      if (inScriptRecord && DATA_RECORD_RE.test(line)) currentHasData = true;
      output.push(line);
    }
  }

  if (!hasSf) return { text: "", hasNonEmptyScript: false };
  while (output.length > 0 && output.at(-1) === "") output.pop();
  return { text: output.join("\n"), hasNonEmptyScript };
}

function mergeLcovParts(partsDir, outputPath, options = {}) {
  const { env = process.env, cwd = process.cwd(), workspaceRoots } = options;
  if (!fs.statSync(partsDir, { throwIfNoEntry: false })?.isDirectory()) {
    throw new Error(`LCOV parts directory is missing: ${partsDir}`);
  }
  const partFiles = fs
    .readdirSync(partsDir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".lcov"))
    .map((entry) => entry.name)
    .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  if (partFiles.length === 0) throw new Error(`No LCOV part files found in ${partsDir}`);

  const roots = normalizeWorkspaceRoots(workspaceRoots ?? [env.GITHUB_WORKSPACE, cwd, REPO_ROOT]);
  const chunks = [];
  let hasNonEmptyScript = false;
  for (const name of partFiles) {
    const part = normalizePartContent(fs.readFileSync(path.join(partsDir, name), "utf8"), roots);
    if (part.hasNonEmptyScript) hasNonEmptyScript = true;
    if (part.text) chunks.push(part.text);
  }
  if (!hasNonEmptyScript) {
    throw new Error(`No non-empty .github/scripts/ LCOV records found in ${partsDir}`);
  }

  const resolvedOutput = path.resolve(outputPath);
  fs.mkdirSync(path.dirname(resolvedOutput), { recursive: true });
  const tempOutput = `${resolvedOutput}.tmp-${process.pid}`;
  try {
    fs.writeFileSync(tempOutput, `${chunks.join("\n")}\n`, "utf8");
    fs.renameSync(tempOutput, resolvedOutput);
  } catch (error) {
    fs.rmSync(tempOutput, { force: true });
    throw error;
  }
}

function runCli(argv, options = {}) {
  const [command, ...rest] = argv;
  if (command === "run") return applyChildOutcome(runNodeTests(rest, options), options.onSignal);
  if (command === "merge") {
    if (rest.length !== 2 || !rest[0] || !rest[1]) {
      throw new Error("usage: node-test-lcov.mts merge <parts-dir> <output-lcov>");
    }
    mergeLcovParts(rest[0], rest[1], options);
    return 0;
  }
  throw new Error("usage: node-test-lcov.mts <run|merge> ...");
}

if (import.meta.main) {
  try {
    process.exitCode = runCli(process.argv.slice(2));
  } catch (error) {
    console.error(`node-test-lcov failed: ${error.message}`);
    process.exitCode = 1;
  }
}

export {
  applyChildOutcome,
  buildTestArgs,
  mergeLcovParts,
  normalizeSourcePath,
  parseRunArgs,
  readSuiteTag,
  resolveLcovDir,
  resolveTestFiles,
  runCli,
  runNodeTests,
  validatePartName,
};
