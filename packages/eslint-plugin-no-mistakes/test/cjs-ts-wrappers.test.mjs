import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { basename, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import tsParser from "@typescript-eslint/parser";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, lint } from "./helpers.mjs";

const languageOptions = {
  ecmaVersion: 2024,
  sourceType: "module",
  parserOptions: { ecmaFeatures: { jsx: true } },
};

// Each directory's saved Oxlint config is the option set for its fixtures.
const groups = [
  {
    rule: "no-vitest-sequential",
    dir: "sequential",
    invalid: [
      "block-runner-alias.test.ts",
      "extended-require.test.ts",
      "destructured-let.test.ts",
      "written-destructured-alias.test.ts",
      "double-import-equals.test.ts",
      "helper.js",
      "inline-expect-eligibility.js",
      "default-import.test.ts",
      "sequence-require.test.ts",
      "wrappers.test.ts",
      "dynamic.test.ts",
      "shapes.test.ts",
      "shadow.test.ts",
      "alias-member.test.ts",
      "var-binding.test.ts",
      "computed-chain.test.ts",
      "default-named.test.ts",
      "fixture-default.test.ts",
      "late-binding.js",
      "nested-destructure.js",
      "let-dynamic.test.ts",
      "member-require.test.ts",
      "reassigned-destructure.test.ts",
      "alias-reassigned.test.ts",
      "reassigned-test-name.test.ts",
      "each-static.test.ts",
      "each-dynamic.test.ts",
      "each-nested.test.ts",
      "pattern-shape.js",
      "inline-dynamic.js",
      "import-static.test.ts",
      "namespace-name.test.ts",
      "import-equals.test.ts",
      "import-equals-fixture.test.ts",
      "namespace-alias.test.ts",
      "each-wrapper.test.ts",
      "default-alias.test.ts",
    ],
    valid: [
      "inline-expect.test.ts",
      "nested-runner-alias.test.ts",
      "not-a-runner.test.ts",
      "builtin-pattern.test.ts",
      "redeclare.js",
      "two-defs.test.js",
      "option-call.test.ts",
      "type-only.test.ts",
      "computed-member.test.ts",
      "alias-plain.test.ts",
      "nested-name.js",
      "computed-destructure.test.ts",
      "computed-registered.test.ts",
      "import-expect.test.ts",
      "inline-other.js",
      "computed-alias.test.ts",
      "namespace-local.test.ts",
      "call-callee.test.ts",
    ],
  },
  {
    rule: "no-vitest-sequential",
    dir: "sequential-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: [
      "dynamic.test.ts",
      "let-dynamic.test.ts",
      "reassigned-destructure.test.ts",
      "alias-reassigned.test.ts",
      "reassigned-test-name.test.ts",
      "each-dynamic.test.ts",
      "each-nested.test.ts",
      "inline-dynamic.js",
      "each-wrapper.test.ts",
    ],
  },
  {
    rule: "module-mock-boundary",
    dir: "boundary",
    invalid: [
      "erased-require.test.ts",
      "mocks.test.ts",
      "dynamic.test.ts",
      "shapes.test.ts",
      "opaque-method.test.ts",
      "identifier-alias.test.ts",
      "call-apply.test.ts",
      "inline-require.test.ts",
      "inline-static.test.ts",
      "opaque-follow.test.ts",
    ],
    valid: [
      "type-only-equals.test.ts",
      "suppressed.test.ts",
      "static-member.test.ts",
      "resolved-computed.test.ts",
      "inline-other.test.ts",
      "let-alias.test.ts",
      "import-equals.test.ts",
      "nested-export-property.test.ts",
    ],
  },
  {
    rule: "module-mock-boundary",
    dir: "boundary-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts", "call-apply.test.ts"],
  },
  {
    rule: "module-mock-preserve-exports",
    dir: "preserve",
    invalid: ["mocks.test.ts", "dynamic.test.ts", "call-apply.test.ts", "opaque-follow.test.ts"],
    valid: ["suppressed.test.ts", "let-alias.test.ts"],
  },
  {
    rule: "module-mock-preserve-exports",
    dir: "preserve-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts", "call-apply.test.ts"],
  },
  {
    rule: "vitest-mock-test-file-naming",
    dir: "naming",
    invalid: [
      "dynamic-apply.test.ts",
      "computed-destructure.test.ts",
      "destructured-vi.test.ts",
      "foo.test.ts",
      "cast-method.test.ts",
      "cast-namespace.test.ts",
      "computed-key.test.ts",
      "import-equals.test.ts",
      "dynamic.test.ts",
      "dynamic-forward.test.ts",
      "shapes.test.ts",
      "member-alias.test.ts",
      "alias.mock.test.ts",
      "mutable-alias.mock.test.ts",
      "stable-mutable.test.ts",
      "pattern-alias.test.ts",
      "utility.test.ts",
    ],
    valid: [
      "foo.mock.test.ts",
      "stable-mutable.mock.test.ts",
      "expect-only.test.ts",
      "default-alias.test.ts",
      "pattern-quiet.test.ts",
    ],
  },
  {
    rule: "vitest-mock-test-file-naming",
    dir: "naming-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts", "pattern-alias.test.ts"],
  },
  {
    rule: "test-no-shared-state",
    dir: "shared",
    invalid: [
      "computed-key.test.ts",
      "same-name-relay.test.ts",
      "cjs.test.ts",
      "wrappers.test.ts",
      "dynamic.test.ts",
      "shapes.test.ts",
      "shadow-cast.test.ts",
      "named-callback.test.ts",
      "named-timeout.test.ts",
      "default-mock.test.ts",
      "member-require.test.ts",
      "member-require-string-key.test.ts",
      "destructured-dynamic.test.ts",
      "unaliased-dynamic.test.ts",
      "member-dynamic.test.ts",
      "member-dynamic-string-key.test.ts",
      "let-dynamic.test.ts",
      "let-namespace.test.ts",
      "nested-call.test.ts",
      "named-default.test.ts",
      "cast-called.test.ts",
      "computed-runner.test.ts",
      "wrapped-describe.test.ts",
    ],
    valid: [
      "computed-modifier.test.ts",
      "computed-binding.test.ts",
      "wrapped-mock.test.ts",
      "type-import.test.ts",
      "not-a-callee.test.ts",
      "suppressed.test.ts",
      "reassign.test.ts",
      "reassigned-dynamic.test.ts",
      "let-namespace-quiet.test.ts",
      "member-receiver.test.ts",
      "playwright-default.test.ts",
      "shadow-call.test.ts",
      "alias-let.test.ts",
      "computed-method.test.ts",
      "let-member-quiet.test.ts",
      "type-default-specifier.test.ts",
      "reassigned-let-receiver.test.ts",
    ],
  },
  {
    rule: "test-no-shared-state",
    dir: "shared-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: [
      "dynamic.test.ts",
      "destructured-dynamic.test.ts",
      "unaliased-dynamic.test.ts",
      "member-dynamic.test.ts",
      "let-dynamic.test.ts",
      "let-namespace.test.ts",
    ],
  },
  {
    rule: "test-no-wall-time-assertions",
    dir: "wall",
    invalid: [
      "clocks.test.ts",
      "wrapped.test.ts",
      "dynamic.test.ts",
      "shapes.test.ts",
      "decoy-timer.test.ts",
    ],
    valid: [
      "computed-matcher.test.ts",
      "fake-timers.test.ts",
      "local-fluent.test.ts",
      "late-fake-timers.test.ts",
      "computed-now.test.ts",
      "computed-not.test.ts",
      "default-timers.test.ts",
      "computed-receiver.test.ts",
    ],
  },
  {
    rule: "test-no-wall-time-assertions",
    dir: "wall-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts"],
  },
  {
    rule: "test-no-error-message-matching",
    dir: "message",
    invalid: [
      "named-default-runner.test.ts",
      "named-default-expect.test.ts",
      "cjs.test.ts",
      "wrappers.test.ts",
      "dynamic.test.ts",
      "require-expect.test.ts",
      "require-runner.test.ts",
      "default-namespace.test.ts",
      "spread-apply.test.ts",
      "static-apply.test.ts",
      "default-expect.test.ts",
      "nested-forward.test.ts",
    ],
    valid: [
      "default-direct.test.ts",
      "spread-call.test.ts",
      "spread-apply-site.test.ts",
      "named-member.test.ts",
    ],
  },
  {
    rule: "test-no-error-message-matching",
    dir: "message-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts"],
  },
  {
    rule: "test-no-delayed-rejects",
    dir: "delayed",
    invalid: [
      "cjs.test.ts",
      "cast.test.ts",
      "dynamic.test.ts",
      "forward-call.test.ts",
      "spread-call.test.ts",
    ],
    valid: ["caught.test.ts", "computed-key.test.ts", "forward-other.test.ts"],
  },
  {
    rule: "test-no-delayed-rejects",
    dir: "delayed-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts", "forward-call.test.ts", "spread-call.test.ts"],
  },
  {
    rule: "test-no-typed-enqueue-fake",
    dir: "enqueue-exact",
    options: [{ singleExportPattern: "^enqueue$" }],
    invalid: [
      "member-framework.test.ts",
      "let-type-query.test.ts",
      "cjs.test.ts",
      "dynamic.test.ts",
      "type-namespace.test.ts",
      "type-qualified.test.ts",
      "wrapped-fn.test.ts",
      "namespace-vi.test.ts",
      "function-type.test.ts",
      "member-vi.test.ts",
      "member-export.test.ts",
      "opaque-receiver.test.ts",
      "namespace-require.test.ts",
      "inline-require.test.ts",
      "let-binding.test.ts",
      "named-default.test.ts",
      "namespace-alias.test.ts",
    ],
    valid: [
      "computed-framework.test.ts",
      "nested-target.test.ts",
      "tuple.test.ts",
      "reassign.test.ts",
      "other-export.test.ts",
      "local-parameters.test.ts",
      "opaque-quiet.test.ts",
      "computed-member.test.ts",
      "computed-vi.test.ts",
      "other-require.test.ts",
      "computed-enqueue.test.ts",
      "computed-method.test.ts",
      "callback-type.test.ts",
      "nested-qualified.test.ts",
      "named-import.test.ts",
    ],
  },
  {
    rule: "test-no-typed-enqueue-fake",
    dir: "enqueue-prefix",
    options: [{ singleExportPattern: "^enqueue" }],
    invalid: ["wrappers.test.ts", "shapes.test.ts"],
  },
  {
    rule: "test-no-typed-enqueue-fake",
    dir: "enqueue-ignore",
    options: [{ singleExportPattern: "^enqueue$", unanalyzable: "ignore" }],
    valid: [
      "dynamic.test.ts",
      "opaque-receiver.test.ts",
      "namespace-require.test.ts",
      "let-binding.test.ts",
      "namespace-alias.test.ts",
    ],
  },
  {
    rule: "vitest-timeout-cap",
    dir: "timeout",
    invalid: [
      "cjs.test.ts",
      "vitest.config.ts",
      "apply.test.ts",
      "call-receiver.test.ts",
      "other-receiver.test.ts",
    ],
    valid: ["dynamic.test.ts"],
  },
  {
    rule: "vitest-timeout-cap",
    dir: "timeout-finding",
    options: [{ unknownValues: "finding" }],
    invalid: [
      "dynamic.test.ts",
      "pattern.config.ts",
      "bare.config.ts",
      "loop.config.ts",
      "object.config.ts",
      "rest.config.ts",
      "default.config.ts",
      "for-in.config.ts",
      "spread-receiver.test.ts",
    ],
    valid: ["vitest.config.ts"],
  },
  {
    rule: "test-no-skips",
    dir: "skips",
    options: [{ testModules: ["./custom-test"] }],
    invalid: [
      "extended-dynamic.test.ts",
      "template-import.test.ts",
      "namespace-relay.test.ts",
      "configured.test.ts",
      "default-import.test.ts",
      "wrappers.test.ts",
      "dynamic.test.ts",
      "awaited.test.ts",
      "awaited-dynamic.test.ts",
      "named-default.test.ts",
      "member-require.js",
      "dynamic-import.test.ts",
      "wrapped-import.test.ts",
      "namespace-describe.test.ts",
      "computed-destructure.js",
      "namespace-computed.js",
      "esm-namespace-computed.test.ts",
    ],
    valid: [
      "not-a-runner.js",
      "computed-runner.js",
      "computed-dynamic.test.ts",
      "nested-configured.js",
      "type-only-import.test.ts",
    ],
  },
  {
    rule: "test-no-skips",
    dir: "skips-ignore",
    options: [{ testModules: ["./custom-test"], unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts", "dynamic-import.test.ts", "awaited-dynamic.test.ts"],
  },
  {
    rule: "test-no-fixed-temp-paths",
    dir: "temp",
    invalid: [
      "native-dynamic.test.ts",
      "paths.test.ts",
      "dynamic.test.ts",
      "promises.test.ts",
      "mock-after.test.ts",
      "process.test.ts",
      "shadow-require.test.ts",
      "import-equals.test.ts",
    ],
    valid: [
      "other-member.test.ts",
      "computed-member.test.ts",
      "computed-pattern.test.ts",
      "computed-unresolved.test.ts",
      "mkdtemp-dynamic.test.ts",
    ],
  },
  {
    rule: "test-no-fixed-temp-paths",
    dir: "temp-ignore",
    options: [{ unanalyzable: "ignore" }],
    valid: ["dynamic.test.ts"],
  },
];

function sourceCase(dir, name, options) {
  return {
    code: fixture(`cjs-ts-wrappers/${dir}/${name}`),
    filename: name,
    ...(options ? { options } : {}),
    ...(name.endsWith(".ts") ? { languageOptions: { parser: tsParser } } : {}),
  };
}

function suiteFor(group) {
  return {
    valid: (group.valid ?? []).map((name) => sourceCase(group.dir, name, group.options)),
    invalid: (group.invalid ?? []).map((name) => sourceCase(group.dir, name, group.options)),
  };
}

describe("CommonJS and TypeScript wrappers", () => {
  it("snapshots every saved fixture", async () => {
    const document = {};
    for (const group of groups) {
      const key = `${group.rule}:${group.dir}`;
      document[key] = snapshotSuite(group.rule, languageOptions, suiteFor(group));
    }
    await expect(snapshotDocument(document)).toMatchFileSnapshot("snapshots/cjs-ts-wrappers.snap");
  }, 60_000);

  it("matches Oxlint line numbers for the saved fixtures", async () => {
    const oxlint = resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint");
    const runGroup = async (group) => {
      const config = resolve(
        __dirname,
        "../../../test-cases/eslint-snippets/fixture/cjs-ts-wrappers",
        group.dir,
        ".oxlintrc.json",
      );
      const saved = JSON.parse(readFileSync(config, "utf8"));
      const configured = saved.rules[`no-mistakes/${group.rule}`];
      assert.deepEqual(
        configured,
        group.options ? ["error", ...group.options] : "error",
        group.dir,
      );
      const names = [...(group.invalid ?? []), ...(group.valid ?? [])];
      const result = await runOxlint(oxlint, config, names);
      assert.ok(result.status === 0 || result.status === 1, `${group.dir}\n${result.stderr}`);
      const diagnostics = JSON.parse(result.stdout).diagnostics.filter((diagnostic) =>
        diagnostic.code.includes(group.rule),
      );
      for (const name of names) {
        const expected = lint(
          fixture(`cjs-ts-wrappers/${group.dir}/${name}`),
          { [`no-mistakes/${group.rule}`]: configured },
          name,
        );
        const actual = diagnostics.filter((diagnostic) => basename(diagnostic.filename) === name);
        assert.deepEqual(
          actual.map((diagnostic) => diagnostic.labels[0].span.line).sort((a, b) => a - b),
          expected.map((finding) => finding.line).sort((a, b) => a - b),
          `${group.dir}/${name}`,
        );
      }
    };
    await mapWithLimit(groups, availableParallelism(), runGroup);
  });
});

function runOxlint(oxlint, config, names) {
  return new Promise((resolveRun, reject) => {
    const child = spawn(
      process.execPath,
      [
        oxlint,
        "--config",
        config,
        "--format",
        "json",
        ...names.map((name) => resolve(config, "..", name)),
      ],
      { stdio: ["ignore", "pipe", "pipe"] },
    );
    let stdout = "";
    let stderr = "";
    child.stdout.setEncoding("utf8").on("data", (chunk) => (stdout += chunk));
    child.stderr.setEncoding("utf8").on("data", (chunk) => (stderr += chunk));
    child.on("error", reject);
    child.on("close", (status) => resolveRun({ status, stdout, stderr }));
  });
}

async function mapWithLimit(items, limit, task) {
  let next = 0;
  const worker = async () => {
    while (next < items.length) await task(items[next++]);
  };
  await Promise.all(Array.from({ length: Math.min(limit, items.length) }, worker));
}
