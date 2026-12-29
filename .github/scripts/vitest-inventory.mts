import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import vm from "node:vm";

const SKIP_DIRS = new Set([".git", "node_modules", "target", "coverage", ".vitest", "dist"]);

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

export { discoverVitestFiles, globToRegExp, loadVitestConfig };
