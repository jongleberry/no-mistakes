"use strict";

const { unwrapExpression } = require("./async-ast");
const { isPromiseMethodCall } = require("./async-disposition-bindings");
const { matchConfirmations, settleTraces } = require("./playwright-navigation-confirmations");
const {
  awaitedOperand,
  copyFlow,
  joinFlows,
  summarizeFlows,
} = require("./playwright-navigation-flow");

function promiseAllMembers(call, context) {
  if (!isPromiseMethodCall(call, context, ["all"])) return null;
  const iterable = unwrapExpression(call.arguments[0]);
  return iterable?.type === "ArrayExpression" ? iterable.elements.map(unwrapExpression) : null;
}

function mergeActions(before, after, complete, superseded) {
  for (const key of ["actions", "possibleActions"]) {
    for (const page of before[key]) {
      if (!after[key].has(page) && !superseded(page)) complete[key].delete(page);
    }
    for (const page of after[key]) {
      if (!before[key].has(page)) complete[key].add(page);
    }
  }
  for (const page of complete.actions) complete.possibleActions.delete(page);
}

function memberActions(baseline, after, awaitedActionStarts) {
  const actions = new Set();
  for (const page of after.actions) {
    if (!baseline.actions.has(page) || awaitedActionStarts?.has(page)) actions.add(page);
  }
  for (const page of after.possibleActions) {
    if (
      awaitedActionStarts?.has(page) ||
      (!baseline.actions.has(page) && !baseline.possibleActions.has(page))
    ) {
      actions.add(page);
    }
  }
  return actions;
}

function filterPending(pendingSet, confirmPending) {
  const next = new Set();
  for (const pending of pendingSet) {
    const obligation = confirmPending(pending);
    if (obligation) next.add(obligation);
  }
  return next;
}

function evaluateMember(entries, baselineFlows, evaluate, isAwaited) {
  const trace = { expired: new Set(), confirmations: new Map(), actionStarts: new Map() };
  const baseline = summarizeFlows(baselineFlows);
  const paths = evaluate(baselineFlows.map(copyFlow), trace);
  const after = paths.length ? summarizeFlows(paths) : baseline;
  entries.push({
    index: entries.length,
    trace,
    baseline,
    after,
    actions: paths.length
      ? memberActions(baseline, after, isAwaited ? trace.actionStarts : undefined)
      : new Set(),
    consumed: new Set(),
    isAwaited,
  });
  return paths;
}

function* nestedMembers(members, context) {
  for (const element of members) {
    const member = unwrapExpression(element);
    const spread = member?.type === "SpreadElement" && unwrapExpression(member.argument);
    const nested =
      spread?.type === "ArrayExpression" ? spread.elements : promiseAllMembers(member, context);
    if (nested) yield* nestedMembers(nested, context);
    else yield member;
  }
}

function collectMembers(members, before, evaluate, entries, context) {
  let sequential = [copyFlow(before)];
  let rejected = false;
  for (const member of nestedMembers(members, context)) {
    if (member?.type === "AwaitExpression") {
      sequential = evaluateMember(
        entries,
        sequential,
        (flows, trace) => evaluate(member, flows, true, trace),
        true,
      );
      if (sequential.length === 0) return [];
      continue;
    }
    sequential = evaluateMember(
      entries,
      sequential,
      (flows, trace) => awaitedOperand(member, flows, trace, evaluate),
      true,
    );
    if (sequential.length === 0) return [];
    const paths = evaluateMember(
      entries,
      sequential,
      (flows, trace) => evaluate(member, flows, true, trace, true),
      false,
    );
    rejected ||= paths.length === 0;
  }
  return rejected ? [] : sequential;
}

function mergeMembers(sequential, entries) {
  const complete = summarizeFlows(sequential);
  const rows = entries.filter((entry) => !entry.isAwaited);
  const latestAwaitedActions = new Map();
  for (const entry of entries.filter((entry) => entry.isAwaited)) {
    for (const page of entry.actions) latestAwaitedActions.set(page, entry);
  }
  for (const [page, entry] of latestAwaitedActions) {
    if (!entry.consumed.has(page)) continue;
    complete.actions.delete(page);
    complete.possibleActions.delete(page);
  }
  for (const { baseline, after, consumed, index } of rows) {
    const retained = copyFlow(after);
    for (const page of consumed) {
      retained.actions.delete(page);
      retained.possibleActions.delete(page);
    }
    mergeActions(
      baseline,
      retained,
      complete,
      (page) => (latestAwaitedActions.get(page)?.index ?? -1) > index,
    );
    for (const pending of baseline.pending) {
      if (!after.pending.has(pending)) complete.pending.delete(pending);
    }
  }
  for (const { baseline, after } of rows) {
    for (const pending of after.pending) {
      if (!baseline.pending.has(pending)) complete.pending.add(pending);
    }
  }
  return complete;
}

function completeMembers(members, before, evaluate, report, parent, context) {
  const entries = [];
  const sequential = collectMembers(members, before, evaluate, entries, context);
  const matched = matchConfirmations(entries);
  function confirmPending(pending) {
    if (!pending.concurrent) return pending;
    if (matched.has(pending.concurrent)) return { ...pending, concurrent: undefined };
    return parent ? pending : null;
  }

  if (sequential.length === 0 || entries.every((entry) => entry.isAwaited)) {
    for (const flow of sequential) flow.pending = filterPending(flow.pending, confirmPending);
    settleTraces(entries, matched, confirmPending, report, parent);
    return sequential;
  }
  const complete = mergeMembers(sequential, entries);
  settleTraces(entries, matched, confirmPending, report, parent, complete);
  complete.pending = filterPending(complete.pending, confirmPending);
  return [complete];
}

function completePromiseAll(members, flows, evaluate, report, parent, context) {
  return flows.reduce(
    (combined, flow) =>
      joinFlows(combined, completeMembers(members, flow, evaluate, report, parent, context)),
    [],
  );
}

module.exports = { completePromiseAll, promiseAllMembers };
