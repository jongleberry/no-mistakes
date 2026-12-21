import { resolve } from "node:path";
import { expect, it } from "vitest";
import { __dirname, fixture, lint, runOxlint } from "./helpers.mjs";

const cwd = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture/local-policy");
const config = resolve(cwd, ".oxlintrc.json");
const { rules } = JSON.parse(fixture("local-policy/.oxlintrc.json"));
const spreadRules = JSON.parse(fixture("local-policy/spread.json")).rules;
const spreadConfig = resolve(cwd, "spread.json");
const spreadSources = {
  "spread-require.ts": fixture("local-policy/spread-require.ts"),
  "spread-require-direct.ts": fixture("local-policy/spread-require-direct.ts"),
  "spread-create-require.ts": fixture("local-policy/spread-create-require.ts"),
  "spread-namespace.ts": fixture("local-policy/spread-namespace.ts"),
  "spread-await.ts": fixture("local-policy/spread-await.ts"),
  "spread-control.ts": fixture("local-policy/spread-control.ts"),
  "rest-require-clean.ts": fixture("local-policy/rest-require-clean.ts"),
  "rest-require-kept.ts": fixture("local-policy/rest-require-kept.ts"),
  "rest-namespace-clean.ts": fixture("local-policy/rest-namespace-clean.ts"),
  "rest-await-clean.ts": fixture("local-policy/rest-await-clean.ts"),
};
const sources = {
  "overrides.ts": fixture("local-policy/overrides.ts"),
  "defaults.ts": fixture("local-policy/defaults.ts"),
  "bolt.ts": fixture("local-policy/bolt.ts"),
  "shuttle.ts": fixture("local-policy/shuttle.ts"),
  "thread.ts": fixture("local-policy/thread.ts"),
  "firing.ts": fixture("local-policy/firing.ts"),
  "require-default.ts": fixture("local-policy/require-default.ts"),

  "kiln.ts": fixture("local-policy/kiln.ts"),
  "tiles.test.mts": fixture("local-policy/tiles.test.mts"),
  "member-guards.ts": fixture("local-policy/member-guards.ts"),
  "switch-guards.ts": fixture("local-policy/switch-guards.ts"),
  "member-cleanup.ts": fixture("local-policy/member-cleanup.ts"),
  "cleanup.ts": fixture("local-policy/cleanup.ts"),
  "member-loop.ts": fixture("local-policy/member-loop.ts"),
  "loop-exits.ts": fixture("local-policy/loop-exits.ts"),
  "timing.ts": fixture("local-policy/timing.ts"),
  "template-keys.ts": fixture("local-policy/template-keys.ts"),
  "bench.ts": fixture("local-policy/bench.ts"),
  "shop.ts": fixture("local-policy/shop.ts"),
  "paths.ts": fixture("local-policy/paths.ts"),
  "property-writes.ts": fixture("local-policy/property-writes.ts"),
  "studio.ts": fixture("local-policy/studio.ts"),
  "glaze.ts": fixture("local-policy/glaze.ts"),
};

it("enforces the same read, ownership and serial boundaries in both hosts", async () => {
  const result = runOxlint({ cwd, config, files: Object.keys(sources) });
  expect(result.status, result.stderr + result.stdout).toBe(1);
  const findings = {};
  for (const [file, source] of Object.entries(sources)) {
    const eslint = lint(source, rules, file).map((m) => [m.line, m.column, m.message]);
    const oxlint = result
      .forFile(file)
      .filter((m) => m.code?.includes("no-mistakes"))
      .map((m) => {
        const { line, column } = m.labels[0].span;
        return [line, column, m.message];
      });
    expect(oxlint.sort(), file).toEqual(eslint.slice().sort());
    findings[file] = eslint;
  }
  await expect(JSON.stringify(findings, null, 2)).toMatchFileSnapshot(
    "./snapshots/local-policy.snap",
  );
});

it("traces exported whole-module spreads in both hosts", async () => {
  const result = runOxlint({ cwd, config: spreadConfig, files: Object.keys(spreadSources) });
  expect(result.status, result.stderr + result.stdout).toBe(1);
  const findings = {};
  for (const [file, source] of Object.entries(spreadSources)) {
    const eslint = lint(source, spreadRules, file).map((m) => [m.line, m.column, m.message]);
    const oxlint = result
      .forFile(file)
      .filter((m) => m.code?.includes("no-mistakes"))
      .map((m) => {
        const { line, column } = m.labels[0].span;
        return [line, column, m.message];
      });
    expect(oxlint.sort(), file).toEqual(eslint.slice().sort());
    findings[file] = eslint;
  }
  await expect(JSON.stringify(findings, null, 2)).toMatchFileSnapshot(
    "./snapshots/factory-spread.snap",
  );
});

it("replaces both serial method lists and honors a custom diagnostic", () => {
  const source = sources["glaze.ts"];
  const results = lint(source, {
    "no-mistakes/no-eager-promise-fanout": [
      "error",
      {
        functions: ["glazeBatch", "glaze"],
        combinators: ["join"],
        methods: ["collect"],
        message: "Wait for cooling.",
      },
    ],
  });
  expect(results.map((m) => [m.line, m.message])).toEqual([[18, "Wait for cooling."]]);
});

it("requires local fetch evidence by default", () => {
  expect(
    lint(
      sources["tiles.test.mts"],
      {
        "no-mistakes/pagination-no-exact-limit-has-next": [
          "error",
          {
            names: ["anotherBatch"],
            bounds: ["capacity"],
          },
        ],
      },
      "tiles.test.mts",
    ),
  ).toEqual([]);
});
