"use strict";

const { memberPropertyName } = require("./async-target-bindings");
const { completionMayThrow } = require("./pagination-completion");
const { isLoop, sharedLoops } = require("./pagination-control-flow");
const { staticPath } = require("./pagination-bounds");
const {
  containingStatement,
  listStatements,
  statementList,
} = require("./pagination-statement-lists");
const {
  containsNode,
  finalizerMayOverrideExit,
  scopeOwner,
  throwCanReachTarget,
} = require("./pagination-throw-reachability");

const ARRAY_GROWTH_METHODS = new Set(["push", "splice", "unshift"]);

// Direct method calls on a static member path, through every reference to its root binding.
function memberMethodCalls(variable, path) {
  const calls = [];
  for (const { identifier } of variable?.references ?? []) {
    let object = identifier;
    while (object.parent?.type === "MemberExpression" && object.parent.object === object) {
      const member = object.parent;
      let callee = member;
      let call = member.parent;
      if (
        call?.type === "ChainExpression" &&
        call.parent?.type === "CallExpression" &&
        call.parent.callee === call
      ) {
        callee = call;
        call = call.parent;
      }
      if (
        staticPath(object) === path &&
        call?.type === "CallExpression" &&
        call.callee === callee
      ) {
        calls.push({ call, method: memberPropertyName(member) });
      }
      object = member;
    }
  }
  return calls;
}

function rowGrowthCalls(variable, path) {
  return memberMethodCalls(variable, path).filter(({ method }) => ARRAY_GROWTH_METHODS.has(method));
}

// The most rows a direct push, unshift or splice can insert. A spread makes the count
// unknown, so the cap is dropped instead of adjusted.
function insertedRows({ call, method }) {
  if (call.arguments.some((argument) => argument.type === "SpreadElement")) return null;
  return method === "splice" ? Math.max(0, call.arguments.length - 2) : call.arguments.length;
}

// A finally block runs even when the try or handler returns or throws, so a comparison in
// that finalizer can still read rows mutated before the exit.
function finallyReachesTarget(exit, target) {
  const owner = scopeOwner(exit);
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (
      node.type === "TryStatement" &&
      containsNode(node.finalizer, target) &&
      (containsNode(node.block, exit) || containsNode(node.handler, exit))
    ) {
      return true;
    }
  }
  return false;
}

// Evaluate the mutation statement apart from the mutation call itself: a later comma or
// property read can throw after rows were inserted but before the adjacent exit runs.
function completionMayThrowOutside(node, excluded) {
  if (!node || typeof node.type !== "string") return false;
  if (node === excluded) return false;
  if (!containsNode(node, excluded)) {
    if (/Function/.test(node.type)) return false;
    return completionMayThrow(node);
  }
  return Object.keys(node).some((key) => {
    if (key === "parent") return false;
    const value = node[key];
    return Array.isArray(value)
      ? value.some((child) => completionMayThrowOutside(child, excluded))
      : completionMayThrowOutside(value, excluded);
  });
}

// A mutation cannot reach a later comparison when the statement immediately after it exits
// the function. Only an adjacent exit is used: an exception in an intervening statement could
// otherwise be caught and still reach the comparison.
function exitsBeforeTarget(call, target) {
  let list = null;
  for (let node = call.parent; node; node = node.parent) {
    if (statementList(node) !== null) {
      list = node;
      break;
    }
  }
  if (list === null) return false;
  const containing = containingStatement(call, list);
  if (containing === null || isLoop(containing)) return false;
  const statements = listStatements(list);
  const next = statements[statements.indexOf(containing) + 1];
  if (
    (next?.type !== "ReturnStatement" && next?.type !== "ThrowStatement") ||
    next.range[1] > target.range[0]
  ) {
    return false;
  }
  const abruptExit =
    next.type === "ThrowStatement" ||
    (next.type === "ReturnStatement" && completionMayThrow(next.argument));
  const mutationThrows =
    completionMayThrowOutside(containing, call) && throwCanReachTarget(call, target);
  const reachesTarget =
    finallyReachesTarget(next, target) ||
    finalizerMayOverrideExit(next, target) ||
    mutationThrows ||
    (abruptExit && throwCanReachTarget(next, target));
  return !reachesTarget;
}

// A mutation inside an iteration statement may run more than once, so its literal argument
// count is not an upper bound. Nested functions are already treated as unknown growth.
function repeatsInLoop(call) {
  for (
    let node = call.parent;
    node && node.type !== "Program" && !/Function/.test(node.type);
    node = node.parent
  ) {
    if (isLoop(node)) return true;
  }
  return false;
}

// Total rows that direct mutations can add between the cap and comparison, or null when
// one mutation inserts an unknown number or may repeat. Calls behind an unconditional exit
// do not count; calls in nested functions are unknown however they are ordered in source.
function growthBetween(calls, start, end) {
  let rows = 0;
  for (const growth of calls) {
    const inserted = insertedRows(growth);
    if (inserted === 0) continue;
    if (scopeOwner(growth.call) !== scopeOwner(end)) return null;
    const inSourceRange =
      growth.call.range[0] > start.range[1] && growth.call.range[0] < end.range[0];
    if (!inSourceRange) {
      if (sharedLoops(growth.call, end).length > 0) return null;
      continue;
    }
    if (exitsBeforeTarget(growth.call, end)) continue;
    if (inserted === null || repeatsInLoop(growth.call)) return null;
    rows += inserted;
  }
  return rows;
}

module.exports = { growthBetween, rowGrowthCalls };
