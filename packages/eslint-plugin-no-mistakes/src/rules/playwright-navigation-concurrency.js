"use strict";

const { unwrapExpression } = require("./async-ast");
const { isPromiseMethodCall } = require("./async-disposition-bindings");
const {
  awaitedOperand,
  copyFlow,
  recordConfirmation,
  summarizeFlows,
} = require("./playwright-navigation-flow");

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
  for (const page of complete.actions) complete.possibleActions.delete(page);
}

function memberActions(baseline, after) {
  const actions = new Set();
  for (const page of after.actions) {
    if (!baseline.actions.has(page)) actions.add(page);
  }
  for (const page of after.possibleActions) {
    if (!baseline.actions.has(page) && !baseline.possibleActions.has(page)) actions.add(page);
  }
  return actions;
}

function eligibleSibling(member, candidate) {
  if (member.isAwaited) return !candidate.isAwaited && candidate.index < member.index;
  if (candidate.isAwaited) return candidate.index > member.index;
  return candidate !== member;
}

function matchConfirmations(entries) {
  const actionsByPage = new Map();
  for (const entry of entries) {
    for (const page of entry.actions) {
      const candidates = actionsByPage.get(page) ?? [];
      candidates.push(entry);
      actionsByPage.set(page, candidates);
    }
  }
  const matched = new Map();
  const awaited = entries.filter((entry) => entry.isAwaited);
  const concurrent = entries.filter((entry) => !entry.isAwaited);
  for (const member of [...awaited, ...concurrent]) {
    const pages = new Map();
    for (const page of member.trace.confirmations.keys()) {
      const candidates = actionsByPage
        .get(page)
        ?.filter(
          (candidate) => !candidate.consumed.has(page) && eligibleSibling(member, candidate),
        );
      const action =
        candidates?.find((candidate) => candidate.after.actions.has(page)) ?? candidates?.[0];
      if (!action) continue;
      pages.set(page, action.after.actions.has(page));
      action.consumed.add(page);
    }
    if (pages.size) matched.set(member.trace, pages);
  }
  return matched;
}

function filterPending(pendingSet, confirmPending) {
  const next = new Set();
  for (const pending of pendingSet) {
    const obligation = confirmPending(pending);
    if (obligation) next.add(obligation);
  }
  return next;
}

function settleTraces(entries, matched, confirmPending, report, parent, complete) {
  for (const { trace } of entries) {
    for (const pending of trace.expired) {
      const obligation = confirmPending(pending);
      if (obligation) report(obligation);
    }
    for (const [page, earlier] of trace.confirmations) {
      const definite = matched.get(trace)?.get(page);
      if (definite === undefined) {
        if (parent) recordConfirmation(parent, page, earlier);
      } else if (definite) {
        for (const pending of earlier) {
          const obligation = confirmPending(pending);
          if (obligation) report(obligation);
          complete?.pending.delete(pending);
        }
      }
    }
  }
}

function evaluateMember(entries, baselineFlows, evaluate, isAwaited) {
  const trace = { expired: new Set(), confirmations: new Map() };
  const baseline = summarizeFlows(baselineFlows);
  const paths = evaluate(baselineFlows.map(copyFlow), trace);
  const after = paths.length ? summarizeFlows(paths) : baseline;
  entries.push({
    index: entries.length,
    trace,
    baseline,
    after,
    actions: memberActions(baseline, after),
    consumed: new Set(),
    isAwaited,
  });
  return paths;
}

function collectMembers(members, before, evaluate, entries, context) {
  let sequential = [copyFlow(before)];
  let rejected = false;
  for (const member of members) {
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
    const nestedGroup = promiseAllMembers(member, context);
    sequential = evaluateMember(
      entries,
      sequential,
      (flows, trace) => (nestedGroup ? flows : awaitedOperand(member, flows, trace, evaluate)),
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
  for (const { actions, consumed } of entries.filter((entry) => entry.isAwaited)) {
    for (const page of actions) latestAwaitedActions.set(page, consumed.has(page));
  }
  for (const [page, consumed] of latestAwaitedActions) {
    if (!consumed) continue;
    complete.actions.delete(page);
    complete.possibleActions.delete(page);
  }
  for (const { baseline, after, consumed } of rows) {
    const retained = copyFlow(after);
    for (const page of consumed) {
      retained.actions.delete(page);
      retained.possibleActions.delete(page);
    }
    mergeActions(baseline, retained, complete);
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
    if (matched.get(pending.concurrent)?.has(pending.page))
      return { ...pending, concurrent: undefined };
    return parent ? { ...pending, concurrent: parent } : null;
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
  return flows.flatMap((flow) => completeMembers(members, flow, evaluate, report, parent, context));
}

module.exports = { completePromiseAll, promiseAllMembers };
