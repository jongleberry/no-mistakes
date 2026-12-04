// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";
import {
  completePromiseAll,
  promiseAllMembers,
} from "../src/rules/playwright-navigation-concurrency";
import {
  applyEvents,
  conditionalFlows,
  emptyFlow,
  summarizeFlows,
} from "../src/rules/playwright-navigation-flow";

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

it("runs only the reachable literal condition branch", () => {
  const flows = [emptyFlow()];
  const outcomes = [];
  const consequent = (current) => {
    outcomes.push("consequent");
    return current;
  };
  const alternate = (current) => {
    outcomes.push("alternate");
    return current;
  };
  for (const value of [true, false]) {
    expect(conditionalFlows({ type: "Literal", value }, flows, consequent, alternate)).toBe(flows);
  }
  expect(outcomes).toEqual(["consequent", "alternate"]);
});

it("consumes a possible action once and ignores a URL check without a trigger", () => {
  const page = {};
  const definite = emptyFlow();
  definite.actions.add(page);
  const alternative = emptyFlow();
  const report = () => {};
  const site = {};
  const flow = summarizeFlows([alternative, definite, definite]);

  applyEvents([flow], { kind: "urlWait", page }, site, report);
  expect(flow.possibleActions).toEqual(new Set());
  expect([...flow.pending].map((pending) => pending.site)).toEqual([site]);

  applyEvents([flow], { kind: "urlWait", page }, {}, report);
  expect([...flow.pending].map((pending) => pending.site)).toEqual([site]);
});

it("records one shared URL confirmation with earlier obligations from each path", () => {
  const page = {};
  const site = {};
  const paths = [emptyFlow(), emptyFlow()];
  const earlier = paths.map((flow) => {
    const obligation = { page: {}, site: {} };
    flow.pending.add(obligation);
    return obligation;
  });
  const trace = { confirmations: new Map() };

  applyEvents(paths, { kind: "urlWait", page }, site, () => {}, trace);
  expect(trace.confirmations.size).toBe(1);
  const [[confirmation, prior]] = [...trace.confirmations];
  expect(prior).toEqual(new Set(earlier));
  for (const flow of paths) {
    const obligation = [...flow.pending].find((pending) => pending.site === site);
    expect(obligation?.concurrent).toBe(confirmation);
  }
});

it("flattens nested static promise group members and leaves nonliteral iterables opaque", () => {
  const { body } = tsParser.parse(
    "Promise.all([...[first], Promise.all([second])]); Promise.all(tasks);",
  );
  const context = {
    sourceCode: { getScope: () => null, scopeManager: { globalScope: { through: [] } } },
  };
  const members = promiseAllMembers(body[0].expression, context);
  expect(members).toHaveLength(2);
  expect(promiseAllMembers(body[1].expression, context)).toBeNull();
  const consumed = [];
  const flows = completePromiseAll(
    members,
    [emptyFlow()],
    (node, paths) => {
      consumed.push(node.name);
      return paths;
    },
    () => {},
    undefined,
    context,
  );
  expect(consumed).toEqual(["first", "second"]);
  expect(flows).toEqual([emptyFlow()]);
});

it("forwards an explicitly awaited nested action to an enclosing URL wait", () => {
  const page = {};
  const wait = { type: "Identifier", name: "wait" };
  const nested = { type: "AwaitExpression" };
  const click = { type: "AwaitExpression" };
  const reported = [];
  const report = (pending) => reported.push(pending.site);
  function evaluate(node, flows, _waits, trace) {
    if (node === nested) return completePromiseAll([click], flows, evaluate, report, trace);
    applyEvents(flows, { kind: node === wait ? "urlWait" : "action", page }, node, report, trace);
    return flows;
  }

  const flows = completePromiseAll([wait, nested], [emptyFlow()], evaluate, report);
  expect(flows).toHaveLength(1);
  expect([...flows[0].pending].map((pending) => pending.site)).toEqual([wait]);
  expect(flows[0].actions.size).toBe(0);
  expect(reported).toEqual([]);
});
