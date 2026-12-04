"use strict";

const { unwrapExpression } = require("./async-ast");
const { isPromiseMethodCall } = require("./async-disposition-bindings");
const {
  matchConfirmations,
  orderedConfirmations,
  settleTraces,
} = require("./playwright-navigation-confirmations");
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

function reconcileActions(complete, rows, latestAwaitedActions) {
  for (const { baseline, after, index } of rows) {
    for (const page of new Set([...baseline.actions, ...baseline.possibleActions])) {
      if (
        after.actions.has(page) ||
        (baseline.possibleActions.has(page) && after.possibleActions.has(page)) ||
        (latestAwaitedActions.get(page)?.index ?? -1) > index
      ) {
        continue;
      }
      const wasDefinite = complete.actions.delete(page);
      if (!after.possibleActions.has(page)) complete.possibleActions.delete(page);
      else if (wasDefinite) complete.possibleActions.add(page);
    }
  }
  for (const { after, actions, consumed } of rows) {
    for (const page of actions) {
      if (consumed.has(page)) continue;
      if (after.actions.has(page)) complete.actions.add(page);
      else complete.possibleActions.add(page);
    }
  }
  for (const page of complete.actions) complete.possibleActions.delete(page);
}

function memberActions(baseline, after, actionStarts) {
  const actions = new Set();
  for (const page of after.actions) {
    if (!baseline.actions.has(page) || actionStarts.has(page)) actions.add(page);
  }
  for (const page of after.possibleActions) {
    if (
      actionStarts.has(page) ||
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

function evaluateMember(entries, baselineFlows, evaluate, isAwaited, advance, prepareTrace) {
  const trace = { expired: new Set(), confirmations: new Map(), actionStarts: new Map() };
  prepareTrace?.(trace);
  const baseline = summarizeFlows(baselineFlows);
  const paths = evaluate(baselineFlows.map(copyFlow), trace);
  const after = paths.length ? summarizeFlows(paths) : baseline;
  const entry = {
    index: entries.length,
    trace,
    baseline,
    after,
    actions: paths.length ? memberActions(baseline, after, trace.actionStarts) : new Set(),
    consumed: new Set(),
    isAwaited,
  };
  entries.push(entry);
  advance(entry);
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

function collectMembers(members, before, evaluate, entries, advance, context, parent) {
  const begin = (trace) => {
    advance.begin(trace);
    const local = trace.confirmAction;
    trace.confirmAction = (page, flows) =>
      local(page, flows) || Boolean(parent?.confirmAction?.(page, flows));
  };
  let sequential = [copyFlow(before)];
  let rejected = false;
  for (const member of nestedMembers(members, context)) {
    if (member?.type === "AwaitExpression") {
      sequential = evaluateMember(
        entries,
        sequential,
        (flows, trace) => evaluate(member, flows, true, trace),
        true,
        advance,
        begin,
      );
      if (sequential.length === 0) return [];
      continue;
    }
    sequential = evaluateMember(
      entries,
      sequential,
      (flows, trace) => awaitedOperand(member, flows, trace, evaluate),
      true,
      advance,
      begin,
    );
    if (sequential.length === 0) return [];
    const paths = evaluateMember(
      entries,
      sequential,
      (flows, trace) => evaluate(member, flows, true, trace, true),
      false,
      advance,
    );
    rejected ||= paths.length === 0;
  }
  return rejected ? [] : sequential;
}

function mergeMembers(sequential, entries, earlyMatches) {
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
  reconcileActions(complete, rows, latestAwaitedActions);
  for (const { baseline, after } of rows) {
    for (const pending of baseline.pending) {
      if (!after.pending.has(pending)) complete.pending.delete(pending);
    }
  }
  for (const { baseline, after } of rows) {
    for (const pending of after.pending) {
      if (!baseline.pending.has(pending) && !earlyMatches.has(pending.concurrent)) {
        complete.pending.add(pending);
      }
    }
  }
  return complete;
}

function completeMembers(members, before, evaluate, report, parent, context) {
  const entries = [];
  const earlyMatches = new Map();
  const advance = orderedConfirmations(earlyMatches);
  const sequential = collectMembers(members, before, evaluate, entries, advance, context, parent);
  const matched = matchConfirmations(entries, earlyMatches);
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
  const complete = sequential.map((flow) => mergeMembers([flow], entries, earlyMatches));
  for (const flow of complete) {
    settleTraces(entries, matched, confirmPending, report, parent, flow);
    flow.pending = filterPending(flow.pending, confirmPending);
  }
  return complete.reduce((joined, flow) => joinFlows(joined, [flow]), []);
}

function completePromiseAll(members, flows, evaluate, report, parent, context) {
  return flows.reduce(
    (combined, flow) =>
      joinFlows(combined, completeMembers(members, flow, evaluate, report, parent, context)),
    [],
  );
}

module.exports = { completePromiseAll, promiseAllMembers };
