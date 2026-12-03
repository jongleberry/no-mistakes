// Consumer check support for eslint-plugin-no-mistakes. Detects the lint setup
// that loads the plugin, reduces linter JSON to no-mistakes diagnostics, and
// compares a baseline run (released plugin) with a candidate run (this commit).
// Design: docs/development/release.md#consumer-check.
const fs = require("node:fs");
const path = require("node:path");

const PLUGIN = "eslint-plugin-no-mistakes";
const OXLINT_CONFIGS = [".oxlintrc.json", ".oxlintrc.jsonc", "oxlint.config.ts", "oxlint.config.mts"];
const ESLINT_CONFIGS = [
  "eslint.config.js",
  "eslint.config.mjs",
  "eslint.config.cjs",
  "eslint.config.ts",
  "eslint.config.mts",
  "eslint.config.cts",
];
const LOCKFILES = [
  ["pnpm-lock.yaml", "pnpm"],
  ["yarn.lock", "yarn"],
  ["package-lock.json", "npm"],
];
const RULE_PATTERN = /^no-mistakes[/(]([^)]+)\)?$/;
const UNUSED_OXLINT_DIRECTIVE = /^Unused (?:eslint|oxlint)-(?:disable|enable) directive\b/;

function detect(dir) {
  const loads = (file) => {
    const config = path.join(dir, file);
    return fs.lstatSync(config, { throwIfNoEntry: false })?.isFile() &&
      fs.readFileSync(config, "utf8").includes(PLUGIN);
  };
  const oxlint = OXLINT_CONFIGS.find(loads);
  const eslint = ESLINT_CONFIGS.find(loads);
  const lock = LOCKFILES.find(([file]) => fs.existsSync(path.join(dir, file)));
  const result = { linter: "none", config: "", packageManager: lock?.[1] ?? "", notice: "" };
  if (oxlint) Object.assign(result, { linter: "oxlint", config: oxlint });
  else if (eslint) Object.assign(result, { linter: "eslint", config: eslint });
  else result.notice = `no oxlint or ESLint config at the repository root loads ${PLUGIN}`;
  if (result.linter !== "none" && !lock) {
    result.notice = "no pnpm, yarn, or npm lockfile at the repository root";
    result.linter = "none";
  }
  return result;
}

function ruleOf(code) {
  return RULE_PATTERN.exec(code ?? "")?.[1] ?? null;
}

function relativeFile(file, root) {
  if (!root || !path.isAbsolute(file)) return file.split(path.sep).join("/");
  return path.relative(root, file).split(path.sep).join("/");
}

function normalize(linter, raw, root) {
  const found = [];
  if (linter === "oxlint") {
    if (!Array.isArray(raw?.diagnostics)) throw new Error("oxlint output is missing its diagnostics array");
    for (const item of raw.diagnostics) {
      if (item.severity === "error" && !item.code && !UNUSED_OXLINT_DIRECTIVE.test(item.message)) {
        const file = item.filename ? relativeFile(item.filename, root) : "consumer source";
        throw new Error(`Oxlint could not lint ${file}: ${item.message}`);
      }
      const rule = ruleOf(item.code);
      if (!rule) continue;
      const line = item.labels?.[0]?.span?.line ?? 0;
      found.push({ rule, file: relativeFile(item.filename ?? "", root), line, message: item.message });
    }
  } else if (linter === "eslint") {
    if (!Array.isArray(raw)) throw new Error("ESLint output must be an array of file results");
    for (const result of raw) {
      if (typeof result?.filePath !== "string" || !Array.isArray(result.messages)) {
        throw new Error("ESLint file result must include a path and messages array");
      }
      for (const item of result.messages) {
        if (item.fatal) throw new Error(`ESLint could not lint ${result.filePath}: ${item.message}`);
        const rule = ruleOf(item.ruleId);
        if (!rule) continue;
        found.push({ rule, file: relativeFile(result.filePath, root), line: item.line ?? 0, message: item.message });
      }
    }
  } else {
    throw new Error(`unknown linter ${linter}`);
  }
  return found.sort(compareFindings);
}

function compareFindings(a, b) {
  return (
    a.rule.localeCompare(b.rule) || a.file.localeCompare(b.file) || a.line - b.line || a.message.localeCompare(b.message)
  );
}

const keyOf = (item) => `${item.rule}\0${item.file}\0${item.line}`;

function countsByKey(items) {
  const counts = new Map();
  for (const item of items) counts.set(keyOf(item), (counts.get(keyOf(item)) ?? 0) + 1);
  return counts;
}

function diffSets(minuend, subtrahend) {
  const remaining = countsByKey(subtrahend);
  const extra = [];
  for (const item of minuend) {
    const left = remaining.get(keyOf(item)) ?? 0;
    if (left > 0) remaining.set(keyOf(item), left - 1);
    else extra.push(item);
  }
  return extra;
}

function compare(baseline, candidate) {
  return {
    added: diffSets(candidate, baseline).sort(compareFindings),
    fixed: diffSets(baseline, candidate).sort(compareFindings),
  };
}

function readJson(file) {
  const raw = fs.readFileSync(file, "utf8");
  try {
    return JSON.parse(raw);
  } catch (error) {
    throw new Error(`${file} is not valid linter JSON output: ${error.message}`, { cause: error });
  }
}

function annotationData(text) {
  return text.replaceAll("%", "%25").replaceAll("\r", "%0D").replaceAll("\n", "%0A");
}

function annotationFile(file) {
  return annotationData(file).replaceAll(":", "%3A").replaceAll(",", "%2C");
}

function render({ added, fixed }) {
  const lines = [];
  const show = (item) => `${item.rule}  ${item.file}:${item.line}  ${item.message}`.replaceAll("\r", "\\r").replaceAll("\n", "\\n");
  for (const item of fixed) lines.push(`fixed: ${show(item)}`);
  for (const item of added) {
    const message = annotationData(`new no-mistakes/${item.rule} diagnostic: ${item.message}`);
    lines.push(`::error file=${annotationFile(item.file)},line=${item.line}::${message}`);
  }
  for (const item of added) lines.push(`new: ${show(item)}`);
  lines.push(`${added.length} new, ${fixed.length} fixed`);
  return lines.join("\n");
}

function main(argv) {
  const [command, ...args] = argv;
  if (command === "detect") {
    const result = detect(path.resolve(args[0]));
    if (result.notice) console.log(`::notice::Skipping the plugin check: ${result.notice}.`);
    const out = [`linter=${result.linter}`, `config=${result.config}`, `package_manager=${result.packageManager}`];
    fs.appendFileSync(process.env.GITHUB_OUTPUT ?? "/dev/stdout", `${out.join("\n")}\n`);
    return 0;
  }
  if (command === "normalize") {
    const [linter, rawFile, outFile, root] = args;
    const items = normalize(linter, readJson(rawFile), root ? path.resolve(root) : "");
    fs.writeFileSync(outFile, `${JSON.stringify(items, null, 2)}\n`);
    console.log(`${items.length} no-mistakes diagnostics in ${rawFile}`);
    return 0;
  }
  if (command === "compare") {
    const result = compare(readJson(args[0]), readJson(args[1]));
    console.log(render(result));
    return result.added.length > 0 ? 1 : 0;
  }
  console.error("usage: consumer-plugin-check.cjs detect <dir> | normalize <oxlint|eslint> <raw> <out> [root] | compare <baseline> <candidate>");
  return 2;
}

if (require.main === module) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(`::error::${annotationData(error.message)}`);
    process.exitCode = 2;
  }
}

module.exports = { detect, normalize, compare, render };
