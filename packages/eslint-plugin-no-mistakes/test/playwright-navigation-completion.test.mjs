// no-mistakes-disable-file test-correspondence -- exercises ordering across the flow and confirmation modules
import { expect, it } from "vitest";
import { importRegistrar, memberApi } from "../src/rules/playwright-import-registrar";
import { settleTraces } from "../src/rules/playwright-navigation-confirmations";
import { completePromiseAll } from "../src/rules/playwright-navigation-concurrency";
import {
  applyEvents,
  awaitedOperand,
  conditionalFlows,
  copyFlow,
  emptyFlow,
  summarizeFlows,
} from "../src/rules/playwright-navigation-flow";

it.each([
  { description: "an explicitly awaited member", member: { type: "AwaitExpression" } },
  {
    description: "an explicitly awaited operand",
    member: { type: "ArrayExpression", elements: [{ type: "AwaitExpression" }] },
  },
  { description: "a promise-valued member", member: { type: "Identifier", name: "navigate" } },
])("reports an expired navigation before $description fails", ({ member }) => {
  const page = {};
  const before = {};
  const next = {};
  const reported = [];
  const flows = completePromiseAll(
    [member],
    [emptyFlow()],
    (_node, paths, _waits, trace) => {
      const expire = (obligation) => trace.expired.add(obligation);
      applyEvents(paths, { kind: "navigation", page }, before, expire, trace);
      applyEvents(paths, { kind: "navigation", page }, next, expire, trace);
      return [];
    },
    (obligation) => reported.push(obligation.site),
  );
  expect(flows).toEqual([]);
  expect(reported).toEqual([before]);
});

it("drops a URL wait with no matching action in an explicitly awaited group", () => {
  const page = {};
  const wait = { type: "AwaitExpression" };
  const flows = completePromiseAll(
    [wait],
    [emptyFlow()],
    (_node, paths, _waits, trace) => {
      applyEvents(paths, { kind: "urlWait", page }, wait, () => {}, trace);
      return paths;
    },
    () => {},
  );
  expect(flows).toEqual([emptyFlow()]);
});

it("retains a possible action when only one path through a concurrent helper can navigate", () => {
  const page = {};
  const click = { type: "Identifier", name: "conditionalClick" };
  const flows = completePromiseAll(
    [click],
    [emptyFlow()],
    (_node, [flow], _waits, trace) => {
      const action = copyFlow(flow);
      applyEvents([action], { kind: "action", page }, click, () => {}, trace);
      return [flow, action];
    },
    () => {},
  );
  expect(flows).toHaveLength(1);
  expect(flows[0].possibleActions).toEqual(new Set([page]));
  expect(flows[0].actions.size).toBe(0);
});

it("settles one concurrent action and retains another page's definite action", () => {
  const page = {};
  const other = {};
  const click = { type: "Identifier", name: "click" };
  const otherClick = { type: "Identifier", name: "otherClick" };
  const wait = { type: "Identifier", name: "wait" };
  const events = new Map([
    [click, { kind: "action", page }],
    [otherClick, { kind: "action", page: other }],
    [wait, { kind: "urlWait", page }],
  ]);
  const flows = completePromiseAll(
    [click, otherClick, wait],
    [emptyFlow()],
    (node, paths, _waits, trace) => {
      applyEvents(paths, events.get(node), node, () => {}, trace);
      return paths;
    },
    () => {},
  );
  expect(flows).toHaveLength(1);
  expect(flows[0].actions).toEqual(new Set([other]));
  expect([...flows[0].pending].map((obligation) => obligation.site)).toEqual([wait]);
});

it("keeps an action definite if all paths perform it", () => {
  const page = {};
  const first = emptyFlow();
  const second = emptyFlow();
  first.actions.add(page);
  second.actions.add(page);
  const flow = summarizeFlows([first, second]);
  expect(flow.actions).toEqual(new Set([page]));
  expect(flow.possibleActions.size).toBe(0);
});

it("clears a direct navigation only with a URL assertion on the same page", () => {
  const page = {};
  const other = {};
  const site = {};
  const flows = [emptyFlow()];
  applyEvents(flows, { kind: "navigation", page }, site, () => {});
  applyEvents(flows, { kind: "urlAssertion", page: other }, {}, () => {});
  expect([...flows[0].pending].map((item) => item.site)).toEqual([site]);
  applyEvents(flows, { kind: "urlAssertion", page }, {}, () => {});
  expect(flows[0].pending.size).toBe(0);
});

it("keeps a confirmed click pending after a second URL assertion", () => {
  const page = {};
  const site = {};
  const flows = [emptyFlow()];
  applyEvents(flows, { kind: "action", page }, {}, () => {});
  applyEvents(flows, { kind: "urlWait", page }, site, () => {});
  applyEvents(flows, { kind: "urlAssertion", page, confirmsAction: true }, {}, () => {});
  expect([...flows[0].pending].map((item) => item.site)).toEqual([site]);
});

it("invalidates only the affected action when a same-file call becomes opaque", () => {
  const page = {};
  const other = {};
  const flow = emptyFlow();
  flow.actions.add(page);
  flow.actions.add(other);
  flow.possibleActions.add(page);
  applyEvents([flow], { kind: "opaque", page }, {}, () => {});
  expect(flow.actions).toEqual(new Set([other]));
  expect(flow.possibleActions.size).toBe(0);
});

it("rejects steps on modified test registrations even when step detection is enabled", () => {
  expect(memberApi({ kind: "test" }, "step", true)).toEqual({ kind: "step" });
  expect(memberApi({ kind: "modifier", key: "only" }, "step", true)).toBeNull();
  expect(memberApi({ kind: "test" }, null, true)).toEqual({
    kind: "opaque",
    reason: "dynamic Playwright test method",
  });
});

it("recognizes a string-literal Playwright import and ignores an unknown export", () => {
  const parent = { source: { value: "@playwright/test" } };
  const namespaceMember = (_source, name) => memberApi({ kind: "namespace" }, name, false);
  const modules = new Set(["@playwright/test"]);
  const imported = (value) => ({
    type: "ImportBinding",
    parent,
    node: { type: "ImportSpecifier", imported: { type: "Literal", value } },
  });
  expect(importRegistrar(imported("test"), modules, namespaceMember)).toEqual({ kind: "test" });
  expect(importRegistrar(imported("unknown"), modules, namespaceMember)).toBeNull();
});

it("drops an expired tentative confirmation without reporting a navigation", () => {
  const page = {};
  const confirmation = { page };
  const earlier = { page, site: {} };
  const trace = { expired: [], confirmations: new Map([[confirmation, new Set([earlier])]]) };
  const action = {
    after: { actions: new Set([page]) },
    trace: { actionStarts: new Map() },
    baseline: { pending: new Set([earlier]) },
  };
  const complete = { pending: new Set([earlier]) };
  const reported = [];
  settleTraces(
    [{ trace }],
    new Map([[confirmation, action]]),
    () => null,
    (item) => reported.push(item),
    undefined,
    complete,
  );
  expect(reported).toEqual([]);
  expect(complete.pending.size).toBe(0);
});

it("confirms an awaited action in the flow that starts a subsequent URL wait", () => {
  const page = {};
  const click = { type: "AwaitExpression" };
  const wait = { type: "Identifier", name: "wait" };
  const flows = completePromiseAll(
    [click, wait],
    [emptyFlow()],
    (node, paths, _waits, trace) => {
      applyEvents(
        paths,
        { kind: node === click ? "action" : "urlWait", page },
        node,
        () => {},
        trace,
      );
      return paths;
    },
    () => {},
  );
  expect(flows[0].actions.size).toBe(0);
  expect([...flows[0].pending].map((item) => item.site)).toEqual([wait]);
});

it("consumes a later awaited action after an earlier concurrent action is consumed", () => {
  const page = {};
  const click = { type: "Identifier", name: "click" };
  const firstWait = { type: "Identifier", name: "firstWait" };
  const secondWait = { type: "Identifier", name: "secondWait" };
  const awaitedClick = { type: "AwaitExpression" };
  const events = new Map([
    [click, { kind: "action", page }],
    [awaitedClick, { kind: "action", page }],
    [firstWait, { kind: "urlWait", page }],
    [secondWait, { kind: "urlWait", page }],
  ]);
  const reports = [];
  const flows = completePromiseAll(
    [click, firstWait, secondWait, awaitedClick],
    [emptyFlow()],
    (node, paths, _waits, trace) => {
      applyEvents(paths, events.get(node), node, () => {}, trace);
      return paths;
    },
    (item) => reports.push(item.site),
  );
  expect(flows[0].actions.size).toBe(0);
  expect([...flows[0].pending].map((item) => item.site)).toEqual([firstWait, secondWait]);
  expect(reports).toEqual([]);
});

it("retains obligations from both paths of an unknown condition", () => {
  const page = {};
  const firstSite = {};
  const secondSite = {};
  function navigation(site) {
    return (flows) => {
      applyEvents(flows, { kind: "navigation", page }, site, () => {});
      return flows;
    };
  }

  const flows = conditionalFlows(
    { type: "Identifier", name: "enabled" },
    [emptyFlow()],
    navigation(firstSite),
    navigation(secondSite),
  );
  expect(flows).toHaveLength(1);
  expect(new Set([...flows[0].pending].map((item) => item.site))).toEqual(
    new Set([firstSite, secondSite]),
  );
});

it("skips later awaited operands when the first one rejects", () => {
  const first = { type: "AwaitExpression" };
  const second = { type: "AwaitExpression" };
  const evaluated = [];
  const flows = awaitedOperand(
    { type: "SequenceExpression", expressions: [first, second] },
    [emptyFlow()],
    undefined,
    (node) => {
      evaluated.push(node);
      return [];
    },
  );
  expect(flows).toEqual([]);
  expect(evaluated).toEqual([first]);
});

it("evaluates the receiver but skips an optional call's argument", () => {
  const receiver = { type: "AwaitExpression" };
  const argument = { type: "AwaitExpression" };
  const initial = [emptyFlow()];
  const evaluated = [];
  const flows = awaitedOperand(
    {
      type: "ChainExpression",
      expression: {
        type: "CallExpression",
        callee: receiver,
        arguments: [argument],
        optional: true,
      },
    },
    initial,
    undefined,
    (node, paths) => {
      evaluated.push(node);
      return paths;
    },
  );
  expect(flows).toBe(initial);
  expect(evaluated).toEqual([receiver]);
});
