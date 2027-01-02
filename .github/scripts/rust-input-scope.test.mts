// ci-suite: rust-selectors
import assert from "node:assert/strict";
import { stripTypeScriptTypes } from "node:module";
import { existsSync, readFileSync, statSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import { Linter } from "eslint";
import { parse } from "yaml";
import { linuxFiles, platformFiles } from "./native-api-files.mts";
import { cliFixture } from "./smoke-tests.mts";
import { isNativeInput, isRustInput, isRustSourceInput } from "./rust-input-scope.mts";
import { scopeOutput } from "./rust-pr-scope.mts";

const repoRoot = path.resolve(import.meta.dirname, "../..");
const rule = parse(
  readFileSync(
    path.join(repoRoot, ".ast-grep/rules/no-unscoped-repository-input-read.yml"),
    "utf8",
  ),
);
const SKIPPED = [
  ".oxlintrc.json",
  ".jscpd.json",
  "sgconfig.yml",
  ".ast-grep/rules/example.yml",
  ".test-correspondence-baseline.json",
  "docs/work-evidence/example/validation.json",
  "packages/eslint-plugin-no-mistakes/src/rules/example.js",
  "plugins/no-mistakes/skills/no-mistakes/agents/openai.yaml",
  ".github/workflows/labeler.yml",
  ".github/scripts/native-api-shards.test.mts",
  ".github/scripts/release-push.sh",
  "package.json",
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "vitest.config.js",
];
const INPUTS = [
  "clippy.toml",
  ".config/nextest.toml",
  "tests/js/setup.js",
  "tests/js/compiled-api-runtime.test.js",
  ".no-mistakes.yml",
  ".github/coverage-patch.yml",
  ".crap-baseline.json",
  ".complexity-baseline.json",
  ".github/workflows/release.yml",
  ".github/actions/start-test-postgres/action.yml",
  ".github/scripts/cargo-cache-inputs.mts",
  ".github/scripts/native-test-archive.mts",
  ".github/scripts/rust-pr-scope.mts",
  ".github/scripts/verify-packaged-crates.mts",
  ".github/scripts/coverage-rustc.sh",
  ".github/scripts/check-coverage-patch.sh",
  ".github/scripts/fixtures/coverage-patch-gate/base/example.json",
  "scripts/skill-references.json",
  "packages/eslint-plugin-no-mistakes/src/index.js",
  "packages/eslint-plugin-no-mistakes/src/index.d.ts",
  "packages/no-mistakes-linux-x64-gnu/package.json",
  "test-cases/eslint-snippets/fixture/executor-append-chain/fragments.ts",
];
const MARKDOWN = /\.(?:mdx?|markdown)$/i;

// Evaluates the rule's `unscoped-input` matcher tree on a quoted Rust string literal.
function matches(node, literal) {
  if (node.regex) return new RegExp(node.regex).test(literal);
  if (node.all) return node.all.every((child) => matches(child, literal));
  if (node.any) return node.any.some((child) => matches(child, literal));
  if (node.not) return !matches(node.not, literal);
  if (node.matches) return matches(rule.utils[node.matches], literal);
  return true;
}
const guardFlags = (repoPath) => matches(rule.utils["unscoped-input"], `"${repoPath}"`);

const linter = new Linter();

function fixtureReference(value) {
  const normalized = value.replaceAll("\\", "/");
  const starts = ["fixtures/", "test-cases/"]
    .map((prefix) => normalized.indexOf(prefix))
    .filter((index) => index >= 0);
  if (starts.length === 0) return undefined;
  return path.posix.normalize(normalized.slice(Math.min(...starts))).replace(/\/$/, "");
}

function isPathCall(node) {
  const callee = node.callee;
  const name =
    callee.type === "Identifier"
      ? callee.name
      : callee.type === "MemberExpression" &&
          !callee.computed &&
          callee.property.type === "Identifier"
        ? callee.property.name
        : "";
  return name === "join" || name === "resolve";
}

function staticPathParts(node, resolveBinding, seen = new Set()) {
  if (!node) return undefined;
  if (node.type === "Literal" && typeof node.value === "string") return [node.value];
  if (node.type === "TemplateLiteral" && node.expressions.length === 0)
    return [node.quasis[0].value.cooked];
  if (
    node.type === "MemberExpression" &&
    !node.computed &&
    node.object.type === "MetaProperty" &&
    node.property.type === "Identifier" &&
    node.property.name === "dirname"
  ) {
    return staticPathParts(
      resolveBinding({ type: "Identifier", name: "__dirname" }),
      resolveBinding,
      seen,
    );
  }
  if (node.type === "Identifier") {
    const init = resolveBinding(node);
    if (init && !seen.has(init)) {
      seen.add(init);
      return staticPathParts(init, resolveBinding, seen);
    }
    return undefined;
  }
  if (node.type !== "CallExpression" || !isPathCall(node)) return undefined;
  const parts = [];
  for (const argument of node.arguments) {
    const part = staticPathParts(argument, resolveBinding, seen);
    if (part === undefined) parts.push(null);
    else parts.push(...part);
  }
  return parts;
}
function staticFixturePath(node, resolveBinding) {
  const parts = staticPathParts(node, resolveBinding);
  if (!parts?.length) return undefined;
  let found;
  let current = [];
  const flush = () => {
    const reference = fixtureReference(current.join("/"));
    if (reference && (!found || reference.length > found.length)) found = reference;
    current = [];
  };
  for (const part of parts) {
    if (part === null) flush();
    else current.push(part);
  }
  flush();
  return {
    value: parts.filter((part) => part !== null).join("/"),
    complete: !parts.includes(null),
    reference: found,
  };
}
function fixtureRelatedPathCall(node, resolveBinding) {
  return node.arguments.some((argument) => {
    const value = staticFixturePath(argument, resolveBinding)?.value;
    const text = value ?? (argument.type === "Identifier" ? argument.name : "");
    return /fixture/i.test(text) || text.includes("test-cases");
  });
}
const exportedConstants = new Map();

function exportedConstant(file, name) {
  const key = `${file}\0${name}`;
  if (exportedConstants.has(key)) return exportedConstants.get(key);
  let found;
  const capture = {
    create() {
      return {
        VariableDeclarator(node) {
          if (node.id.type === "Identifier" && node.id.name === name) found = node.init;
        },
      };
    },
  };
  const rawSource = readFileSync(file, "utf8");
  const source = file.endsWith(".mts")
    ? stripTypeScriptTypes(rawSource, { mode: "strip" })
    : rawSource;
  linter.verify(
    source,
    {
      files: ["**/*.{js,cjs,mjs,mts}"],
      languageOptions: {
        ecmaVersion: "latest",
        sourceType: file.endsWith(".mjs") || file.endsWith(".mts") ? "module" : "commonjs",
      },
      plugins: { capture: { rules: { capture } } },
      rules: { "capture/capture": "error" },
    },
    file,
  );
  exportedConstants.set(key, found);
  return found;
}

function resolveLocalModule(file, specifier) {
  if (!specifier.startsWith("./") && !specifier.startsWith("../")) return undefined;
  const base = path.resolve(path.dirname(file), specifier);
  for (const candidate of [base, `${base}.js`, `${base}.cjs`, `${base}.mts`]) {
    if (existsSync(candidate) && statSync(candidate).isFile()) return candidate;
  }
  return undefined;
}
function scanJsFixtureReferences(file) {
  const dependencies = new Set();
  const references = new Set();
  const unresolved = [];
  const addValue = (value) => {
    const reference = value === undefined ? undefined : fixtureReference(value);
    if (reference) references.add(reference);
  };
  const addDependency = (specifier) => {
    if (typeof specifier !== "string") return;
    const resolved = resolveLocalModule(file, specifier);
    if (resolved) dependencies.add(resolved);
  };
  const capture = {
    create(context) {
      const sourceCode = context.sourceCode;
      const resolveBinding = (node) => {
        if (node.name === "__dirname") return { type: "Literal", value: path.dirname(file) };
        for (let scope = sourceCode.getScope(node); scope; scope = scope.upper) {
          const variable = scope.variables.find((candidate) => candidate.name === node.name);
          if (!variable) continue;
          const importDef = variable.defs.find(
            (candidate) => candidate.node.type === "ImportSpecifier",
          );
          if (importDef?.parent?.type === "ImportDeclaration") {
            const moduleFile = resolveLocalModule(file, importDef.parent.source.value);
            const importedName = importDef.node.imported?.name ?? node.name;
            if (moduleFile) return exportedConstant(moduleFile, importedName);
          }
          const definition = variable.defs.find(
            (candidate) => candidate.node.type === "VariableDeclarator",
          );
          const init = definition?.node.init;
          if (
            init?.type === "CallExpression" &&
            init.callee.type === "Identifier" &&
            init.callee.name === "require" &&
            init.arguments[0]?.type === "Literal"
          ) {
            const moduleFile = resolveLocalModule(file, init.arguments[0].value);
            if (moduleFile) return exportedConstant(moduleFile, node.name);
          }
          return init;
        }
        return undefined;
      };
      const pathOperand = (node) =>
        node.parent?.type === "CallExpression" && isPathCall(node.parent);
      return {
        ImportDeclaration(node) {
          addDependency(node.source.value);
        },
        Literal(node) {
          if (typeof node.value === "string" && !pathOperand(node)) addValue(node.value);
        },
        TemplateLiteral(node) {
          if (node.expressions.length === 0 && !pathOperand(node))
            addValue(node.quasis[0].value.cooked);
        },
        CallExpression(node) {
          const value = staticFixturePath(node, resolveBinding);
          if (value?.complete) addValue(value.value);
          const coveredPrefix = value?.reference;
          if (coveredPrefix) references.add(coveredPrefix);
          if (
            isPathCall(node) &&
            fixtureRelatedPathCall(node, resolveBinding) &&
            (!value || !value.complete) &&
            !coveredPrefix
          ) {
            unresolved.push(`${file}:${node.loc.start.line}: unresolved fixture path`);
          }
          if (
            node.callee.type === "Identifier" &&
            node.callee.name === "require" &&
            node.arguments[0]?.type === "Literal"
          ) {
            addDependency(node.arguments[0].value);
          }
        },
      };
    },
  };
  const rawSource = readFileSync(file, "utf8");
  const source = file.endsWith(".mts")
    ? stripTypeScriptTypes(rawSource, { mode: "strip" })
    : rawSource;
  const messages = linter.verify(
    source,
    {
      files: ["**/*.{js,cjs,mjs,mts}"],
      languageOptions: {
        ecmaVersion: "latest",
        sourceType: file.endsWith(".mjs") || file.endsWith(".mts") ? "module" : "commonjs",
      },
      plugins: { capture: { rules: { capture } } },
      rules: { "capture/capture": "error" },
    },
    file,
  );
  assert.deepEqual(messages, [], file);
  return { dependencies, references, unresolved };
}

function nativeFixtureReferences() {
  const references = new Set();
  const unresolved = [];
  const scannedJs = new Set();
  const visitJs = (file) => {
    if (scannedJs.has(file)) return;
    scannedJs.add(file);
    const scan = scanJsFixtureReferences(file);
    for (const reference of scan.references) references.add(reference);
    unresolved.push(...scan.unresolved);
    for (const dependency of scan.dependencies) visitJs(dependency);
  };
  for (const file of [
    ".github/scripts/native-api-files.mts",
    ".github/scripts/smoke.mts",
    ".github/scripts/smoke-tests.mts",
    ...platformFiles,
  ]) {
    visitJs(path.resolve(repoRoot, file));
  }
  return { references: [...references].sort(), unresolved };
}

// spawnSync truncates stdout at 1 MiB by default, which cut the list mid-path and made
// the guard comparison depend on where the cut landed (a bare `fixtures` prefix).
const listing = spawnSync("git", ["-C", repoRoot, "ls-files", "-z"], {
  encoding: "utf8",
  maxBuffer: 256 * 1024 * 1024,
});
assert.equal(listing.error, undefined, "git ls-files must not be truncated");
const tracked = listing.stdout.split("\0").filter(Boolean);

test("the AST guard flags exactly the tracked files the selector skips", () => {
  assert.ok(tracked.length > 1000);
  const disagreements = tracked
    // Markdown under the lint-only snippet tree is an input for the selector but not for the guard.
    .filter((file) => !file.startsWith("test-cases/eslint-snippets/"))
    // The guard allows whole documentation folders; only their Markdown is an input.
    .filter(
      (file) => !/^(docs\/|plugins\/no-mistakes\/skills\/|plugins\/no-mistakes-rules\/)/.test(file),
    )
    // Nested Cargo and toolchain files are inputs at any depth; Rust reads them by crate path.
    .filter(
      (file) =>
        !/\/(?:Cargo\.(?:toml|lock)|rust-toolchain(?:\.toml)?|\.?clippy\.toml)$|\/\.cargo\//.test(
          file,
        ),
    )
    .filter((file) => guardFlags(file) === isRustInput(file));
  assert.deepEqual(disagreements, []);
});

test("the AST guard flags unknown top-level paths and allows Rust inputs", () => {
  for (const file of ["evals/x.json", ".husky/pre-push", "scripts/run-evals.sh", "plan.md"]) {
    assert.equal(guardFlags(`../../${file}`), true, file);
    assert.equal(isRustInput(file), false, file);
  }
  for (const file of ["../../Cargo.toml", "../../crates/x/src/lib.rs", "../../fixtures", ".."]) {
    assert.equal(guardFlags(file), false, file);
  }
});

test("clippy scope is the compile-input subset of the Rust input allowlist", () => {
  for (const file of tracked.filter((name) => !MARKDOWN.test(name))) {
    if (isRustSourceInput(file)) assert.equal(isRustInput(file), true, file);
  }
  for (const file of [
    ".no-mistakes.yml",
    ".github/workflows/ci.yml",
    "packages/no-mistakes/index.js",
  ]) {
    assert.equal(isRustInput(file), true, file);
    assert.equal(isRustSourceInput(file), false, file);
  }
});

for (const file of SKIPPED) {
  test(`allowlist skips ${file}`, () => assert.equal(isRustInput(file), false));
}
for (const file of INPUTS) {
  test(`allowlist runs ${file}`, () => assert.equal(isRustInput(file), true));
}

test("every native API test file is a Rust input", () => {
  for (const file of [...platformFiles, ...linuxFiles]) assert.equal(isRustInput(file), true, file);
});

test("native smoke and platform API fixture references are native inputs", () => {
  const { references, unresolved } = nativeFixtureReferences();
  assert.deepEqual(unresolved, []);
  assert.ok(references.includes(cliFixture), "the smoke CLI fixture reference must be discovered");
  const uncovered = references.filter((reference) => {
    if (isNativeInput(reference)) return false;
    const probe = `${reference}/__no_mistakes_native_input_probe__`;
    return !isNativeInput(probe) || !isNativeInput(`${probe}.md`);
  });
  assert.deepEqual(uncovered, []);
});

test("rust-pr-scope skips Rust and every crate job for JS dependency and Vitest config diffs", () => {
  const expected = [
    "rust=false",
    "rust-coverage-packages=[]",
    "rust-lockfile=false",
    "rust-actions-rules=false",
    "rust-invocation=false",
    "rust-complexity=false",
    "rust-coverage=false",
    "rust-postgres=false",
    "rust-rule-kernel=false",
    "rust-queues-rules=false",
    "rust-testing-rules=false",
    "rust-playwright=false",
    "rust-impacted-checks=false",
    "rust-tsconfig-gate=false",
    "rust-workflow-topology=false",
    "rust-dynamodb=false",
    "rust-napi=false",
    "rust-ts-facts=false",
    "native=false",
    "",
  ].join("\n");
  const cli = spawnSync(process.execPath, [path.join(import.meta.dirname, "rust-pr-scope.mts")], {
    input: "M\0pnpm-lock.yaml\0",
    encoding: "utf8",
  });
  assert.equal(cli.status, 0, cli.stderr);
  assert.equal(cli.stdout, "shadow=false\n" + expected);
  // None of these is a Rust input, so no workspace graph is loaded and this can run in process.
  const configs = ["package.json", "pnpm-workspace.yaml", "vitest.config.js"];
  assert.equal(scopeOutput(configs.map((file) => ({ status: "M", path: file }))), expected);
});

test("no-platform-cfg-outside-platform-crate keeps src/tests production files in scope", () => {
  const platformRule = parse(
    readFileSync(
      path.join(repoRoot, ".ast-grep/rules/no-platform-cfg-outside-platform-crate.yml"),
      "utf8",
    ),
  );
  const inScope = (file) =>
    platformRule.files.some((glob) => path.posix.matchesGlob(file, glob)) &&
    !platformRule.ignores.some((glob) => path.posix.matchesGlob(file, glob));
  for (const production of [
    "crates/no-mistakes/src/tests/mod.rs",
    "crates/no-mistakes/src/tests/plan.rs",
    "crates/no-mistakes/src/diagnostics/memory.rs",
    "crates/no-mistakes-napi/src/filesystem.rs",
    "crates/no-mistakes/src/tests/prepared_plan/cross_framework.rs",
  ]) {
    assert.equal(inScope(production), true, production);
  }
  for (const ignored of [
    "crates/no-mistakes-invocation/src/platform/fs/unix.rs",
    "crates/no-mistakes/src/tests/args/tests.rs",
    "crates/no-mistakes/src/tests/why_tests.rs",
    "crates/no-mistakes/src/tests/configured_plan/tests/changed_test_policy.rs",
    "crates/no-mistakes-napi/src/tests/check.rs",
  ]) {
    assert.equal(inScope(ignored), false, ignored);
  }
});

test("isNativeInput selects platform, N-API, packaging, and native CI inputs only", () => {
  for (const file of [
    "crates/no-mistakes-invocation/src/lib.rs",
    "crates/no-mistakes-invocation/README.md",
    "crates/no-mistakes-napi/src/lib.rs",
    "fixtures/invocation/deadline-json/unicode.json",
    "fixtures/napi/real-addon-dependencies/entry.ts",
    "fixtures/napi/derived-resolve-fact-parity/README.md",
    "crates/no-mistakes-cli/tests/common/saved_fixture.rs",
    "fixtures/check/aggregate-agents-md-max-size/AGENTS.md",
    "fixtures/check-runner/empty/.no-mistakes.yml",
    "fixtures/parser-count/signature-impact/utils.mts",
    "fixtures/test-plan/native-class-filters/managed/LinkedChecks.csproj",
    "fixtures/test-plan/test-runner-selector-grouping/package.json",
    "fixtures/tsconfig/paths-precedence/tsconfig.json",
    "fixtures/tsconfig/symlink-workspace/real/src/entry.ts",
    "fixtures/codebase/deep-chains-base/dep.ts",
    "fixtures/codebase/dependencies/bounded-import-closure/src/entry.ts",
    "fixtures/gitignore/auto-import-declarations/web/generated/imports.d.ts",
    "fixtures/gitignore/forbidden-dependencies-untracked-resource/data/route.json",
    "test-cases/codebase-analysis/check-configured-only/fixture/src/a.ts",
    "test-cases/integration-tests/declared-deadlines/fixture/review.yml",
    "test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget/src/App/App.csproj",
    "test-cases/rules/github-actions-download-integrity/fixture/helpers/.no-mistakes.yml",
    "test-cases/rules/postgres-require-query-annotation/fixture/helper-tracing-excluded-roots/src/index.ts",
    "test-cases/rules/production-exports-only-used-by-tests/fixture/native/csharp/shared-check.yml",
    "tests/js/compiled-api-runtime.test.js",
    "packages/no-mistakes/index.js",
    "packages/no-mistakes-darwin-arm64/package.json",
    "packages/no-mistakes-win32-x64-msvc/package.json",
    "Cargo.toml",
    "crates/no-mistakes/Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "rust-toolchain",
    ".cargo/config.toml",
    "crates/no-mistakes/build.rs",
    "crates/no-mistakes-napi/build.rs",
    ".github/workflows/ci.yml",
    ".github/workflows/release.yml",
    ".github/workflows/native-build-timings.yml",
    ".github/coverage-patch.yml",
    ".github/actions/start-test-postgres/action.yml",
    ".github/scripts/rust-pr-scope.mts",
    ".github/scripts/build-native.mts",
  ]) {
    assert.equal(isNativeInput(file), true, file);
  }
  for (const file of [
    "crates/no-mistakes/src/lib.rs",
    "crates/no-mistakes-postgres-sql/src/lib.rs",
    "crates/no-mistakes-postgres-engine/src/lib.rs",
    "crates/no-mistakes-postgres-rules/src/lib.rs",
    "crates/no-mistakes-lockfile/src/lib.rs",
    "crates/no-mistakes-ts-facts/src/ast.rs",
    "crates/no-mistakes-ts-analysis/src/lib.rs",
    "crates/no-mistakes-rules-actions/src/download_integrity.rs",
    "crates/no-mistakes-rules-quality/src/lib.rs",
    "crates/no-mistakes-queue-engine/src/priority_mix.rs",
    "crates/no-mistakes-rules-queues/src/queue_rate_limit_error_delay/mod.rs",
    "crates/no-mistakes-playwright/src/lib.rs",
    "crates/no-mistakes-metrics/src/lib.rs",
    "crates/no-mistakes-coverage/src/lib.rs",
    "crates/no-mistakes-rule-kernel/src/lib.rs",
    "fixtures/postgres/erased-visit/walk.sql",
    "fixtures/parser-count/other/file.ts",
    "fixtures/tsconfig/other/tsconfig.json",
    "fixtures/lockfile/pnpm-parser/basic.yaml",
    "test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget-case-insensitive/.no-mistakes.yml",
    "test-cases/rules/github-actions-composite-step-schema/fixture/fail/.no-mistakes.yml",
    "test-cases/rules/production-exports-only-used-by-tests/fixture/native/swift/default.yml",
    "docs/development/ci-builds.md",
    "README.md",
    "CONTRIBUTING.md",
    "packages/no-mistakes/README.md",
    ".cargo/README.md",
    "tests/js/README.md",
    "packages/eslint-plugin-no-mistakes/src/index.js",
    ".github/workflows/labeler.yml",
    ".github/scripts/rust-pr-scope.test.mts",
    ".github/scripts/fixtures/rust-coverage-timings.json",
    "package.json",
    "pnpm-lock.yaml",
  ]) {
    assert.equal(isNativeInput(file), false, file);
  }
});
