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

function actionCount(counts, page) {
  return counts.get(page) ?? { all: 0, definite: 0 };
}

function buildSiblingCheckers(awaited, rows, unawaitedActions, awaitedActions) {
  const checkers = new Map();
  for (const { trace, priorActions } of awaited) {
    checkers.set(trace, (page) => actionCount(priorActions, page));
  }
  for (const { trace, actions, after, priorAwaited } of rows) {
    checkers.set(trace, (page) => {
      const concurrent = actionCount(unawaitedActions, page);
      const sequential = actionCount(awaitedActions, page);
      const prior = actionCount(priorAwaited, page);
      const own = actions.has(page);
      return {
        all: concurrent.all - Number(own) + sequential.all - prior.all,
        definite:
          concurrent.definite -
          Number(own && after.actions.has(page)) +
          sequential.definite -
          prior.definite,
      };
    });
  }
  return checkers;
}

function memberActions(baseline, after, counts) {
  const added = new Set();
  for (const page of after.actions) {
    if (!baseline.actions.has(page)) added.add(page);
  }
  for (const page of after.possibleActions) {
    if (!baseline.actions.has(page) && !baseline.possibleActions.has(page)) added.add(page);
  }
  for (const page of added) {
    const count = actionCount(counts, page);
    counts.set(page, {
      all: count.all + 1,
      definite: count.definite + Number(after.actions.has(page)),
    });
  }
  return added;
}

function filterPending(pendingSet, confirmPending) {
  const next = new Set();
  for (const pending of pendingSet) {
    const obligation = confirmPending(pending);
    if (obligation) next.add(obligation);
  }
  return next;
}

function settleTraces(
  traces,
  checkers,
  confirmPending,
  report,
  parent,
  complete,
  remainingActions,
) {
  for (const { trace, isAwaited, priorActions } of traces) {
    for (const pending of trace.expired) {
      const obligation = confirmPending(pending);
      if (obligation) report(obligation);
    }
    for (const [page, earlier] of trace.confirmations) {
      const matched = checkers.get(trace)?.(page);
      if (!matched?.all) {
        if (parent) recordConfirmation(parent, page, earlier);
        continue;
      }
      if (matched.definite) {
        for (const pending of earlier) {
          const obligation = confirmPending(pending);
          if (obligation) report(obligation);
          complete?.pending.delete(pending);
        }
      }
      const preserve =
        isAwaited &&
        (remainingActions.sequential?.has(page) ||
          actionCount(remainingActions.unawaited, page).all > actionCount(priorActions, page).all);
      if (!preserve) {
        complete?.actions.delete(page);
        complete?.possibleActions.delete(page);
      }
    }
  }
}

function completeMembers(members, before, evaluate, report, parent) {
  let sequential = [copyFlow(before)];
  const rows = [];
  const awaited = [];
  const unawaitedActions = new Map();
  const awaitedActions = new Map();

  for (const member of members) {
    const trace = { expired: new Set(), confirmations: new Map() };
    if (member?.type === "AwaitExpression") {
      const baseline = summarizeFlows(sequential);
      const paths = evaluate(member, sequential.map(copyFlow), true, trace);
      if (paths.length === 0) return null;
      awaited.push({ trace, priorActions: new Map(unawaitedActions), isAwaited: true });
      memberActions(baseline, summarizeFlows(paths), awaitedActions);
      sequential = paths;
      continue;
    }
    const operandBaseline = summarizeFlows(sequential);
    const operandTrace = { expired: new Set(), confirmations: new Map() };
    sequential = awaitedOperand(member, sequential.map(copyFlow), operandTrace, evaluate);
    if (sequential.length === 0) return null;
    awaited.push({ trace: operandTrace, priorActions: new Map(unawaitedActions), isAwaited: true });
    memberActions(operandBaseline, summarizeFlows(sequential), awaitedActions);
    const baseline = summarizeFlows(sequential);
    const paths = evaluate(member, sequential.map(copyFlow), true, trace, true);
    if (paths.length === 0) return null;
    const after = summarizeFlows(paths);
    const actions = memberActions(baseline, after, unawaitedActions);
    rows.push({
      trace,
      baseline,
      after,
      actions,
      priorAwaited: new Map(awaitedActions),
      isAwaited: false,
    });
  }

  const checkers = buildSiblingCheckers(awaited, rows, unawaitedActions, awaitedActions);
  function confirmPending(pending) {
    if (!pending.concurrent) return pending;
    if (checkers.get(pending.concurrent)?.(pending.page).all)
      return { ...pending, concurrent: undefined };
    return parent ? { ...pending, concurrent: parent } : null;
  }

  if (rows.length === 0) {
    for (const flow of sequential) flow.pending = filterPending(flow.pending, confirmPending);
    settleTraces(awaited, checkers, confirmPending, report, parent, null, {
      unawaited: unawaitedActions,
    });
    return sequential;
  }

  const complete = summarizeFlows(sequential);
  const sequentialActions = new Set([...complete.actions, ...complete.possibleActions]);
  for (const { baseline, after } of rows) mergeActions(baseline, after, complete);
  for (const { baseline, after } of rows) {
    for (const pending of baseline.pending) {
      if (!after.pending.has(pending)) complete.pending.delete(pending);
    }
  }
  for (const { baseline, after } of rows) {
    for (const pending of after.pending) {
      if (!baseline.pending.has(pending)) complete.pending.add(pending);
    }
  }
  settleTraces([...awaited, ...rows], checkers, confirmPending, report, parent, complete, {
    sequential: sequentialActions,
    unawaited: unawaitedActions,
  });
  complete.pending = filterPending(complete.pending, confirmPending);
  return [complete];
}

function completePromiseAll(members, flows, evaluate, report, parent) {
  return flows.flatMap((flow) => completeMembers(members, flow, evaluate, report, parent) ?? []);
}

module.exports = { completePromiseAll, promiseAllMembers };
