"use strict";

const { findContainingFunction, isTransparentExpression, traverse } = require("./async-ast");
const { findVariable } = require("./async-target-bindings");
const { contains, isFresh } = require("./test-no-shared-state-fresh");
const {
  collectPatternNames,
  mutationRootName,
  mutationSegments,
} = require("./test-no-shared-state-helpers");

const ALWAYS_RUN_CHILDREN = new Set([
  "AwaitExpression",
  "BlockStatement",
  "ExpressionStatement",
  "ReturnStatement",
  "SequenceExpression",
]);

function runsWithParent(parent, child) {
  if (parent.type === "TryStatement")
    return child === parent.finalizer || (child === parent.block && !parent.handler);
  if (parent.type === "AssignmentExpression") return parent.operator === "=";
  return isTransparentExpression(parent) || ALWAYS_RUN_CHILDREN.has(parent.type);
}

// Every call of the hook reaches the assignment: no branch, loop, catch or earlier return.
function alwaysRuns(node, hook, context) {
  for (let child = node; child.parent !== hook; child = child.parent)
    if (!runsWithParent(child.parent, child)) return false;
  let returnsEarlier = false;
  traverse(context, hook, (item) => {
    if (item.type === "ReturnStatement" && item.range[1] <= node.range[0]) returnsEarlier = true;
  });
  return !returnsEarlier;
}

function hasPatternDefault(node, context) {
  let found = false;
  traverse(context, node, (item) => {
    if (item.type === "AssignmentPattern") found = true;
  });
  return found;
}

// What one hook assignment leaves in each shared variable it writes.
function assignmentResets(node, isHook, context) {
  const { left, right } = node;
  const hook = findContainingFunction(node);
  if (left.type === "MemberExpression") {
    const name = mutationRootName(left);
    return name ? [{ name, at: mutationSegments(left), hook, value: right, from: [] }] : [];
  }
  const whole = left.type === "Identifier";
  const runs = Boolean(hook) && isHook(hook) && alwaysRuns(node, hook, context);
  return [...collectPatternNames(left)].map((name) => {
    const variable = findVariable(context.sourceCode.getScope(node), name);
    // Reading the variable, as `list = list.concat(x)` and `count += 1` do, keeps its old state.
    const keepsState = variable?.references.some(
      (reference) => reference.isRead() && contains(node, reference.identifier),
    );
    return {
      name,
      at: [],
      hook,
      certain: runs && !keepsState,
      value: keepsState || hasPatternDefault(left, context) ? null : right,
      from: whole ? [] : [null],
    };
  });
}

function overlaps(prefix, path) {
  return (
    prefix.length <= path.length &&
    prefix.every((key, index) => key === null || path[index] === null || key === path[index])
  );
}

// `path` is the changed object below the variable, or null when the variable itself is assigned.
function resetCovers(resets, path, context) {
  if (!resets.some((reset) => reset.certain)) return false;
  if (path === null) return true;
  return resets
    .filter((reset) => overlaps(reset.at, path))
    .every(({ at, from, hook, value }) =>
      isFresh(value, [...from, ...path.slice(at.length)], { context, hook }),
    );
}

module.exports = { assignmentResets, resetCovers };
