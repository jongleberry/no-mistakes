// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";
import { completePromiseAll } from "../src/rules/playwright-navigation-concurrency";
import { emptyFlow } from "../src/rules/playwright-navigation-flow";

function groupSnapshot(name) {
  const rule = "playwright-assert-after-navigation";
  const path = `${rule}/${name}.spec.ts`;
  const filename = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", path);
  return snapshotDocument({
    ruleTester: snapshotSuite(
      rule,
      { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
      { invalid: [{ code: fixture(path), filename }] },
    ),
  });
}

it("snapshots navigation ordering and individual URL confirmations in promise groups", async () => {
  await expect(groupSnapshot("ordered-confirmation")).toMatchFileSnapshot(
    "snapshots/playwright-navigation-ordered.snap",
  );
});

it("snapshots repeated awaited actions and inline spread members", async () => {
  await expect(groupSnapshot("repeated-group-actions")).toMatchFileSnapshot(
    "snapshots/playwright-navigation-repeated-actions.snap",
  );
});

it("snapshots ordered clicks from explicitly awaited helpers", async () => {
  await expect(groupSnapshot("helper-action-order")).toMatchFileSnapshot(
    "snapshots/playwright-navigation-helper-action-order.snap",
  );
});

it("bounds states across consecutive conditional promise groups and keeps all obligations", () => {
  const members = [{ type: "AwaitExpression" }];
  const report = () => {};
  const obligations = [];
  const overflowObligation = { page: {}, site: {} };
  let flows = [emptyFlow()];
  for (let index = 0; index < 7; index += 1) {
    const page = {};
    const obligation = { page, site: {} };
    obligations.push(obligation);
    flows = completePromiseAll(
      members,
      flows,
      (_member, [flow]) => {
        const pending = new Set([...flow.pending, obligation]);
        if (index === 5 && flow.actions.size === 0) pending.add(overflowObligation);
        return [
          { ...flow, actions: new Set([...flow.actions, page]) },
          { ...flow, pending },
        ];
      },
      report,
    );
    expect(flows).toHaveLength(Math.min(2 ** (index + 1), 33));
  }
  const overflow = flows.find((flow) => flow.possibleActions.size > 0);
  expect(overflow?.pending.has(overflowObligation)).toBe(true);
  expect(new Set(flows.flatMap((flow) => [...flow.pending]))).toEqual(
    new Set([...obligations, overflowObligation]),
  );
});
