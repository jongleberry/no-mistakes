"use strict";

const { unwrapExpression } = require("./async-ast");
const { isPromiseMethodCall } = require("./async-disposition-bindings");
const { copyFlow, summarizeFlows } = require("./playwright-navigation-flow");

function promiseAllMembers(call, context) {
  if (!isPromiseMethodCall(call, context, ["all"])) return null;
  const iterable = unwrapExpression(call.arguments[0]);
  return iterable?.type === "ArrayExpression" ? iterable.elements.map(unwrapExpression) : null;
}

function mergeActions(before, after, complete) {
  for (const key of ["actions", "possibleActions"]) {
    for (const page of before[key]) {
      if (!after[key].has(page)) complete[key].delete(page);
    }
    for (const page of after[key]) {
      if (!before[key].has(page)) complete[key].add(page);
    }
  }
}

function completeMembers(members, before, evaluate, report, parent) {
  const rows = [];
  const actionCounts = new Map();
  for (const member of members) {
    const trace = { expired: new Set(), confirmations: new Set() };
    const paths = evaluate(member, [copyFlow(before)], true, trace);
    if (paths.length === 0) return null;
    const after = summarizeFlows(paths);
    const actions = new Set([...after.actions, ...after.possibleActions]);
    for (const page of actions) actionCounts.set(page, (actionCounts.get(page) ?? 0) + 1);
    rows.push({ trace, after, actions });
  }

  const complete = copyFlow(before);
  for (const { after } of rows) mergeActions(before, after, complete);

  for (const { trace, after, actions } of rows) {
    const hasSiblingAction = (page) => (actionCounts.get(page) ?? 0) > Number(actions.has(page));
    function confirmed(pending) {
      if (pending.concurrent !== trace) return pending;
      if (hasSiblingAction(pending.page)) return { ...pending, concurrent: undefined };
      return parent ? { ...pending, concurrent: parent } : null;
    }
    for (const pending of before.pending) {
      if (!after.pending.has(pending)) complete.pending.delete(pending);
    }
    // Every member starts with the same state, so sibling assertions cannot clear a new check.
    for (const pending of after.pending) {
      if (before.pending.has(pending)) continue;
      const obligation = confirmed(pending);
      if (obligation) complete.pending.add(obligation);
    }
    for (const pending of trace.expired) {
      const obligation = confirmed(pending);
      if (obligation) report(obligation);
    }
    for (const page of trace.confirmations) {
      if (hasSiblingAction(page)) {
        complete.actions.delete(page);
        complete.possibleActions.delete(page);
      } else {
        parent?.confirmations.add(page);
      }
    }
  }
  return complete;
}

function completePromiseAll(members, flows, evaluate, report, parent) {
  return flows
    .map((flow) => completeMembers(members, flow, evaluate, report, parent))
    .filter(Boolean);
}

module.exports = { completePromiseAll, promiseAllMembers };
