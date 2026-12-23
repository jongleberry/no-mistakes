"use strict";

const { findContainingFunction, isTransparentExpression, traverse } = require("./async-ast");
const { findVariable } = require("./async-target-bindings");
const { contains, isFresh, overlaps } = require("./test-no-shared-state-fresh");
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

// Does `node` read the variable, directly or through a local such as `const prior = count`?
function readsVariable(node, variable, hook, context, seen = new Set()) {
  const isRead = (item) =>
    item.references.some((ref) => ref.isRead() && contains(node, ref.identifier));
  if (isRead(variable)) return true;
  const locals = [];
  let scope = context.sourceCode.getScope(node);
  for (; scope && hook && contains(hook, scope.block); scope = scope.upper)
    locals.push(...scope.variables.filter((local) => !seen.has(local) && isRead(local)));
  for (const local of locals) seen.add(local);
  return locals
    .flatMap((local) => local.references.map((ref) => ref.writeExpr))
    .some((value) => value && readsVariable(value, variable, hook, context, seen));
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
    const keepsState = Boolean(variable) && readsVariable(node, variable, hook, context);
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
