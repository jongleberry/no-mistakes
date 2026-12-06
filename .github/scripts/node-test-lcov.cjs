const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const DEFAULT_PARTS_DIR = ".coverage-patch/scripts/parts";
const COVERAGE_INCLUDE = ".github/scripts/**/*.cjs";
const COVERAGE_EXCLUDES = ["**/*.test.cjs", ".github/scripts/fixtures/**"];
const REPO_ROOT = path.resolve(__dirname, "../..");
const DATA_RECORD_RE = /^(?:DA|BRDA|FN|FNDA):/;
const PART_NAME_RE = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;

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

function runNodeTests(argv, options = {}) {
  if (argv.length < 3 || argv[1] !== "--") {
    throw new Error("usage: node-test-lcov.cjs run <part> -- <test-files...>");
  }
  const part = validatePartName(argv[0]);
  const testFiles = argv.slice(2);
  for (const file of testFiles) {
    if (!fs.existsSync(file)) throw new Error(`Missing test file: ${file}`);
  }
  const { env = process.env, execPath = process.execPath, spawn = spawnSync } = options;
  const lcovDir = resolveLcovDir(env);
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
      throw new Error("usage: node-test-lcov.cjs merge <parts-dir> <output-lcov>");
    }
    mergeLcovParts(rest[0], rest[1], options);
    return 0;
  }
  throw new Error("usage: node-test-lcov.cjs <run|merge> ...");
}

if (require.main === module) {
  try {
    process.exitCode = runCli(process.argv.slice(2));
  } catch (error) {
    console.error(`node-test-lcov failed: ${error.message}`);
    process.exitCode = 1;
  }
}

module.exports = {
  applyChildOutcome,
  buildTestArgs,
  mergeLcovParts,
  normalizeSourcePath,
  resolveLcovDir,
  runCli,
  runNodeTests,
  validatePartName,
};
