"use strict";

const { findContainingFunction, isTransparentExpression, traverse } = require("./async-ast");
const { findVariable } = require("./async-target-bindings");
const { freshState, isFresh } = require("./test-no-shared-state-fresh");
const { collectPatternNames } = require("./test-no-shared-state-helpers");
const { contains } = require("./test-no-shared-state-paths");
const { freshUse } = require("./test-no-shared-state-writes");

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

// The shared variables that one hook assignment gives a value.
function assignmentResets(node, roleOf, context) {
  const { left, right } = node;
  if (left.type === "MemberExpression") return [];
  const hook = findContainingFunction(node);
  const role = hook && roleOf(hook);
  const runs = (role === "before" || role === "after") && alwaysRuns(node, hook, context);
  return [...collectPatternNames(left)].map((name) => {
    const variable = findVariable(context.sourceCode.getScope(node), name);
    // Reading the variable, as `list = list.concat(x)` and `count += 1` do, keeps its old state.
    const keepsState = Boolean(variable) && readsVariable(node, variable, hook, context);
    return {
      name,
      certain: runs && !keepsState,
      from: left.type === "Identifier" ? [] : [null],
      role,
      state: freshState(context, hook ?? node, Boolean(role)),
      value: keepsState || hasPatternDefault(left, context) ? null : right,
      variable,
    };
  });
}

// The outermost function around `use` that can run before `change` in the same test: a hook of
// its suite, the test itself or a helper. Null for other tests and for code that runs once.
function owningFunction(use, change, roleOf) {
  let owner = null;
  for (let fn = findContainingFunction(use); fn; fn = findContainingFunction(fn)) {
    const role = roleOf(fn);
    if (role === "suite") return owner;
    if (role === "test") return contains(fn, change) ? fn : null;
    owner = fn;
    if (role) {
      let suite = findContainingFunction(fn);
      while (suite && roleOf(suite) !== "suite") suite = findContainingFunction(suite);
      return !suite || contains(suite, change) ? fn : null;
    }
  }
  return owner;
}

// Do all uses of the variable that `change` can see leave a new object at `path`?
function onlyFreshUses(variable, path, change, roleOf, context) {
  return variable.references.every((reference) => {
    const { identifier, writeExpr } = reference;
    const owner = owningFunction(identifier, change, roleOf);
    if (!owner) return true;
    const inHook = ["before", "after"].includes(roleOf(owner));
    const state = freshState(context, owner, inHook);
    if (!reference.isWrite()) return freshUse(identifier, path, state);
    // The resets hold what hooks assign.
    if (inHook || !writeExpr) return true;
    const from = identifier.parent.type === "AssignmentExpression" ? [] : [null];
    return isFresh(writeExpr, [...from, ...path], state);
  });
}

// `path` is the changed object below the variable, or null when the variable itself is assigned.
function resetCovers(resets, path, change, roleOf, context) {
  const certain = resets.filter((reset) => reset.certain);
  if (certain.length === 0) return false;
  if (path === null) return true;
  const { variable } = certain[0];
  // With `afterEach` alone, the first test gets the value from the declaration.
  const { node } = variable.defs[0];
  const starts =
    certain.some((reset) => reset.role === "before") ||
    !node.init ||
    isFresh(node.init, path, freshState(context, node, false));
  return (
    starts &&
    resets.every(({ from, state, value }) => isFresh(value, [...from, ...path], state)) &&
    onlyFreshUses(variable, path, change, roleOf, context)
  );
}

module.exports = { assignmentResets, resetCovers };
