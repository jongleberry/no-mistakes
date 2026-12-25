"use strict";

const { isFunction } = require("./async-ast");

const LOOPS = new Set([
  "DoWhileStatement",
  "ForInStatement",
  "ForOfStatement",
  "ForStatement",
  "WhileStatement",
]);
const TERMINATORS = new Set([
  "BreakStatement",
  "ContinueStatement",
  "ReturnStatement",
  "ThrowStatement",
]);

function contains(outer, inner) {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

// The lowest node that holds both. The test holds both, so there is one.
function sharedParent(write, change) {
  let current = change;
  while (!contains(current, write)) current = current.parent;
  return current;
}

// A nested function runs where it is called, so its place in the file says nothing about order.
function isInNestedFunction(node, root) {
  for (let current = node.parent; current && current !== root; current = current.parent)
    if (isFunction(current)) return true;
  return false;
}

function loopHoldsBoth(write, change, root) {
  for (let current = change.parent; current && current !== root; current = current.parent)
    if (LOOPS.has(current.type) && contains(current, write)) return true;
  return false;
}

function terminates(statement) {
  const last = statement?.type === "BlockStatement" ? statement.body.at(-1) : statement;
  return TERMINATORS.has(last?.type);
}

// The case whose statements hold the node, or -1. The test of a case can run before a later case.
function caseOf(parent, node) {
  return parent.cases.findIndex((item) => item.consequent.some((part) => contains(part, node)));
}

// `write` stands before `change` here. Can the statement run only one of them? `try` and `catch`
// can run both, in that order.
function runsOnlyOne(parent, write, change) {
  if (parent.type === "IfStatement" || parent.type === "ConditionalExpression")
    return (
      contains(parent.consequent, write) &&
      Boolean(parent.alternate) &&
      contains(parent.alternate, change)
    );
  if (parent.type !== "SwitchStatement") return false;
  const [from, to] = [caseOf(parent, write), caseOf(parent, change)];
  return (
    from >= 0 && parent.cases.slice(from, to).some((item) => terminates(item.consequent.at(-1)))
  );
}

// Can this write put a shared object into the variable before `change` runs? `root` is the test.
// The answer is yes when the order is not certain.
function canRunBefore(write, change, root) {
  if (
    contains(change, write) ||
    isInNestedFunction(write, root) ||
    isInNestedFunction(change, root) ||
    loopHoldsBoth(write, change, root)
  )
    return true;
  if (write.range[0] > change.range[0]) return false;
  return !runsOnlyOne(sharedParent(write, change), write, change);
}

module.exports = { canRunBefore };
