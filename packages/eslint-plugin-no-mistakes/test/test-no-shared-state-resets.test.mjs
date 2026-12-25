import { createRequire } from "node:module";
import tsParser from "@typescript-eslint/parser";
import { Linter } from "eslint";
import { expect, it } from "vitest";
import { compareMarkedSnippets, pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const require = createRequire(import.meta.url);
const sharedStateRule = require("../src/rules/test-no-shared-state.js");
const rule = "test-no-shared-state";
const dir = `${rule}/resets`;
const files = [
  "cart.test.ts",
  "cart-without-hook.test.ts",
  "fresh-values.test.ts",
  "hooks.test.ts",
  "before-all.test.ts",
  "uncertain-hooks.test.ts",
  "shared-values.test.ts",
  "local-values.test.ts",
  "concurrent.test.ts",
  "value-forms.test.ts",
  "taken-values.test.ts",
  "required-values.test.js",
  "grouped-values.test.ts",
  "write-order.test.ts",
  "uncertain-order.test.ts",
  "two-suites.test.ts",
  "named-suite.test.ts",
  "named-suite-hooks.test.ts",
  "named-serial-suite.test.ts",
  "outer-suite-hooks.test.ts",
  "unread-uses.test.ts",
  "later-write.test.ts",
  "filled-values.test.ts",
  "later-values.test.ts",
  "every-value.test.ts",
  "every-test.test.ts",
  "runner.spec.mjs",
];

it("treats a value assigned before every test as a reset", async () => {
  const cases = compareMarkedSnippets({ rule, dir, files });
  for (const { expected, reported } of cases) expect(reported).toEqual(expected);
  await expect(snapshotDocument(cases)).toMatchFileSnapshot(
    "snapshots/test-no-shared-state-resets.snap",
  );
}, 30_000);

it("never counts a beforeAll assignment as a reset", () => {
  const source = fixture(`${dir}/before-all.test.ts`);
  const lines = (option) =>
    pluginFindings(source, rule, option, "before-all.test.ts").map((finding) => finding.line);
  expect(lines({ allowBeforeAllAssignments: false })).toEqual([12, 22]);
  expect(lines({ allowBeforeAllAssignments: true })).toEqual([12, 22]);
});

// Counts how often the rule reads the parent or the range of a node while it judges the file.
// Every walk over the tree and every scan of the references reads one of them.
function countingRule(count) {
  return {
    ...sharedStateRule,
    create(context) {
      const visitors = sharedStateRule.create(context);
      return {
        ...visitors,
        "Program:exit"(program) {
          const nodes = [program];
          for (const node of nodes) {
            for (const key of context.sourceCode.visitorKeys[node.type]) {
              for (const child of [node[key]].flat()) if (child) nodes.push(child);
            }
          }
          for (const node of nodes) {
            for (const property of ["parent", "range"]) {
              const value = node[property];
              Object.defineProperty(node, property, {
                configurable: true,
                get: () => (count(), value),
              });
            }
          }
          visitors["Program:exit"](program);
        },
      };
    },
  };
}

function judge(name) {
  let reads = 0;
  const messages = new Linter().verify(
    fixture(`test-no-shared-state/scaling/${name}`),
    [
      {
        files: ["**/*.ts"],
        languageOptions: { parser: tsParser },
        plugins: { counted: { rules: { shared: countingRule(() => (reads += 1)) } } },
        rules: { "counted/shared": "error" },
      },
    ],
    { filename: name },
  );
  return { reads, findings: messages.length };
}

// Twice the tests may cost about twice the reads. Work that grows with the square costs four times.
it.each([
  ["reset", 0, 0],
  ["no-reset", 15, 30],
])("judges twice the tests of a %s file with about twice the work", (shape, few, many) => {
  const small = judge(`${shape}-15.test.ts`);
  const large = judge(`${shape}-30.test.ts`);

  expect([small.findings, large.findings]).toEqual([few, many]);
  expect(large.reads / small.reads).toBeLessThan(2.5);
});
