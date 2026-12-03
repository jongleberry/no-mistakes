// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";
import { completePromiseAll } from "../src/rules/playwright-navigation-concurrency";
import { emptyFlow } from "../src/rules/playwright-navigation-flow";

it("snapshots navigation ordering and individual URL confirmations in promise groups", async () => {
  const rule = "playwright-assert-after-navigation";
  const path = `${rule}/ordered-confirmation.spec.ts`;
  const filename = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", path);
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        { invalid: [{ code: fixture(path), filename }] },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-navigation-ordered.snap");
});

it("bounds states across consecutive conditional promise groups and keeps all obligations", () => {
  const members = [{ type: "AwaitExpression" }];
  const page = {};
  const report = () => {};
  const obligations = [];
  let flows = [emptyFlow()];
  for (let index = 0; index < 8; index += 1) {
    const obligation = { page, site: {} };
    obligations.push(obligation);
    flows = completePromiseAll(
      members,
      flows,
      (_member, [flow]) => [
        { ...flow, actions: new Set([page]) },
        { ...flow, actions: new Set(), pending: new Set([...flow.pending, obligation]) },
      ],
      report,
    );
    expect(flows.length).toBeLessThanOrEqual(33);
  }
  expect(new Set(flows.flatMap((flow) => [...flow.pending]))).toEqual(new Set(obligations));
});
