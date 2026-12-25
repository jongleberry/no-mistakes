"use strict";

const { isFunction } = require("./async-ast");

const LOOPS = new Set([
  "DoWhileStatement",
  "ForInStatement",
  "ForOfStatement",
  "ForStatement",
  "WhileStatement",
]);

function contains(outer, inner) {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

function ancestors(node, root) {
  const found = new Set();
  for (let current = node; current && current !== root; current = current.parent)
    found.add(current);
  return found;
}

function sharedParent(write, change, root) {
  const parents = ancestors(write, root);
  for (let current = change; current && current !== root; current = current.parent)
    if (parents.has(current)) return current;
  return null;
}

// A nested function can run before a later call, or again on its next pass.
function nestedWrite(write, root) {
  for (let current = write.parent; current && current !== root; current = current.parent)
    if (isFunction(current)) return true;
  return false;
}

function loopHoldsBoth(write, change, root) {
  for (let current = change.parent; current && current !== root; current = current.parent)
    if (LOOPS.has(current.type) && contains(current, write)) return true;
  return false;
}

function lastStatement(statement) {
  if (statement?.type !== "BlockStatement") return statement;
  return statement.body.at(-1) ?? null;
}

function terminates(statement) {
  const last = lastStatement(statement);
  return (
    last?.type === "BreakStatement" ||
    last?.type === "ContinueStatement" ||
    last?.type === "ReturnStatement" ||
    last?.type === "ThrowStatement"
  );
}

function branchOf(parent, node) {
  if (parent.type === "IfStatement" || parent.type === "ConditionalExpression") {
    if (contains(parent.consequent, node)) return "then";
    if (parent.alternate && contains(parent.alternate, node)) return "else";
    return "test";
  }
  if (parent.type === "TryStatement") {
    if (contains(parent.block, node)) return "try";
    if (parent.handler && contains(parent.handler, node)) return "catch";
    if (parent.finalizer && contains(parent.finalizer, node)) return "finally";
  }
  if (parent.type === "SwitchStatement") {
    if (contains(parent.discriminant, node)) return "disc";
    return parent.cases.find((item) => contains(item, node)) ?? null;
  }
  return null;
}

function casesAreSeparate(parent, left, right) {
  if (left === "disc" || right === "disc" || left === right) return false;
  const start = parent.cases.indexOf(left);
  const end = parent.cases.indexOf(right);
  if (start < 0 || end < 0) return false;
  const [from, to] = start < end ? [start, end] : [end, start];
  for (let index = from; index < to; index += 1)
    if (terminates(parent.cases[index].consequent.at(-1))) return true;
  return false;
}

function exclusiveBranches(write, change, root) {
  const parent = sharedParent(write, change, root);
  if (!parent) return false;
  const left = branchOf(parent, write);
  const right = branchOf(parent, change);
  if (!left || !right || left === right) return false;
  if (parent.type === "IfStatement" || parent.type === "ConditionalExpression")
    return left !== "test" && right !== "test";
  if (parent.type === "TryStatement")
    return (left === "try" && right === "catch") || (left === "catch" && right === "try");
  return parent.type === "SwitchStatement" && casesAreSeparate(parent, left, right);
}

// Can this write put a shared object into the variable before `change` runs?
function canRunBefore(write, change, root) {
  if (contains(change, write) || nestedWrite(write, root) || loopHoldsBoth(write, change, root))
    return true;
  if (exclusiveBranches(write, change, root)) return false;
  return write.range[0] < change.range[0];
}

module.exports = { canRunBefore };
