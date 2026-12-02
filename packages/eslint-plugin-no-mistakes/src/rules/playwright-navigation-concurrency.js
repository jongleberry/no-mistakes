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

function completeMembers(members, before, evaluate, newNavigations) {
  const complete = copyFlow(before);
  for (const member of members) {
    const paths = evaluate(member, [copyFlow(before)], true);
    if (paths.length === 0) return null;
    const after = summarizeFlows(paths);
    for (const pending of before.pending) {
      if (!after.pending.has(pending)) complete.pending.delete(pending);
    }
    for (const pending of after.pending) {
      if (!before.pending.has(pending)) newNavigations.add(pending);
    }
    mergeActions(before, after, complete);
  }
  return complete;
}

function completePromiseAll(members, flows, evaluate, getEvent) {
  const concurrent = [];
  const confirmations = [];
  for (const member of members) {
    const event = getEvent(member);
    if (event?.kind === "urlWait" || event?.confirmsAction) confirmations.push(member);
    else concurrent.push(member);
  }

  const completed = [];
  for (const flow of flows) {
    const newNavigations = new Set();
    const settled = completeMembers(concurrent, flow, evaluate, newNavigations);
    if (!settled) continue;
    const confirmed = completeMembers(confirmations, settled, evaluate, newNavigations);
    // An assertion in one member cannot clear navigation started in a sibling member.
    for (const pending of newNavigations) confirmed.pending.add(pending);
    completed.push(confirmed);
  }
  return completed;
}

module.exports = { completePromiseAll, promiseAllMembers };
