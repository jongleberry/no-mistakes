"use strict";

const {
  findContainingFunction,
  findContainingRoot,
  isFunction,
  isTransparentExpression,
  traverse,
} = require("./async-ast");
const { findVariable } = require("./async-target-bindings");
const { rootIdentifier } = require("./import-member");
const { createFreshness } = require("./test-no-shared-state-fresh");

const ALWAYS_RUN_CHILDREN = new Set([
  "AwaitExpression",
  "BlockStatement",
  "ExpressionStatement",
  "ReturnStatement",
  "SequenceExpression",
]);
const PATTERN_PARTS = new Set(["ArrayPattern", "ObjectPattern", "Property", "RestElement"]);
// These use a value without passing the object on.
const READS = new Set([
  "BinaryExpression",
  "ExpressionStatement",
  "TemplateLiteral",
  "UnaryExpression",
  "UpdateExpression",
]);

function contains(outer, inner) {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

function runsWithParent(parent, child) {
  if (parent.type === "TryStatement")
    return child === parent.finalizer || (child === parent.block && !parent.handler);
  if (parent.type === "AssignmentExpression") return parent.operator === "=";
  return isTransparentExpression(parent) || ALWAYS_RUN_CHILDREN.has(parent.type);
}

// Does every run of `root`, a function or the file, reach the node: no branch, loop, catch or
// earlier return?
function alwaysRuns(node, root, context) {
  for (let child = node; child.parent !== root; child = child.parent)
    if (!runsWithParent(child.parent, child)) return false;
  let returnsEarlier = false;
  traverse(context, root, (item) => {
    if (item.type === "ReturnStatement" && item.range[1] <= node.range[0]) returnsEarlier = true;
  });
  return !returnsEarlier;
}

// Does `node` read the variable, directly or through a local such as `const prior = count`?
function readsVariable(node, variable, hook, context, seen = new Set()) {
  const isRead = (item) =>
    item.references.some((ref) => ref.isRead() && contains(node, ref.identifier));
  if (isRead(variable)) return true;
  const locals = [];
  let scope = context.sourceCode.getScope(node);
  for (; scope && contains(hook, scope.block); scope = scope.upper)
    locals.push(...scope.variables.filter((local) => !seen.has(local) && isRead(local)));
  for (const local of locals) seen.add(local);
  return locals
    .flatMap((local) => local.references.map((ref) => ref.writeExpr))
    .some((value) => value && readsVariable(value, variable, hook, context, seen));
}

// The `x = value` that writes this name, also in a pattern without a default for it.
function plainAssignment(identifier) {
  let target = identifier;
  while (PATTERN_PARTS.has(target.parent.type) || isTransparentExpression(target.parent))
    target = target.parent;
  const { parent } = target;
  return parent.type === "AssignmentExpression" && parent.left === target && parent.operator === "="
    ? parent
    : null;
}

function createResets(context, roles) {
  const isNew = createFreshness(context);

  // Does this hook run for every test that uses the variable? It stands at the top of the file,
  // or of a suite that holds every use.
  function runsForEveryUse(call, hook, variable) {
    const root = findContainingRoot(call);
    if (isFunction(root) && !roles.registrations(root).some(({ role }) => role === "suite"))
      return false;
    return (
      alwaysRuns(call, root, context) &&
      variable.references.every(
        ({ identifier, init }) => init || contains(root, identifier) || contains(hook, identifier),
      )
    );
  }

  // When this write resets the variable for every test: "before" it, "after" it, or not at all.
  function resetTimes({ identifier }, variable) {
    const assignment = plainAssignment(identifier);
    const hook = assignment && findContainingFunction(assignment);
    if (!hook || !alwaysRuns(assignment, hook, context)) return [];
    // `list = list.concat(x)` keeps the old state.
    if (readsVariable(assignment, variable, hook, context)) return [];
    return roles
      .registrations(hook)
      .filter(({ role }) => role === "before" || role === "after")
      .filter(({ call }) => runsForEveryUse(call, hook, variable))
      .map(({ role }) => role);
  }

  // Is this use in a test unable to put a shared object into the variable or hand the object on?
  function keepsNew(identifier) {
    let node = identifier;
    for (;;) {
      const { parent } = node;
      const isRead =
        parent.object === node ||
        isTransparentExpression(parent) ||
        parent.type === "AwaitExpression" ||
        (parent.type === "CallExpression" &&
          parent.callee === node &&
          parent.arguments.every(isNew));
      if (!isRead) break;
      node = parent;
    }
    const { parent } = node;
    if (parent.type === "AssignmentExpression") return parent.left === node && isNew(parent.right);
    if (parent.type === "CallExpression")
      return parent.callee !== node && rootIdentifier(parent.callee)?.name === "expect";
    return READS.has(parent.type);
  }

  // Is every value that the variable can hold in this test new, and used only by the test?
  function holdsNewValues(variable, segments, change, times) {
    const { init } = variable.defs[0].node;
    // With `afterEach` alone, the first test gets the value from the declaration.
    if (!times.includes("before") && init && !isNew(init)) return false;
    const test = roles.testAround(change);
    return variable.references.every((reference) => {
      const { identifier } = reference;
      const owner = roles.testAround(identifier);
      if (reference.init || (owner && owner !== test)) return true;
      if (reference.isWrite()) {
        const assignment = plainAssignment(identifier);
        return Boolean(assignment) && isNew(assignment.right);
      }
      return Boolean(owner) && (segments.length === 0 || keepsNew(identifier));
    });
  }

  function findReset(name, change) {
    const variable = findVariable(context.sourceCode.getScope(change), name);
    const writes = (variable?.references ?? []).filter((ref) => ref.isWrite() && !ref.init);
    const times = writes.flatMap((write) => resetTimes(write, variable));
    return { test: times.length > 0 && roles.testAround(change), times, variable, writes };
  }

  return {
    // Is this write in a test undone before another test can see it? `segments` holds the keys
    // from the variable to the changed object, or is null when the variable itself is assigned.
    covers(name, segments, change) {
      const { test, times, variable } = findReset(name, change);
      if (!test) return false;
      return segments === null || holdsNewValues(variable, segments, change, times);
    },
    // Does a reset hide that the test puts an object into the variable that may be shared?
    hidesSharedValue(name, change) {
      const { test, writes } = findReset(name, change);
      return (
        Boolean(test) &&
        writes.some(({ identifier }) => {
          const value = plainAssignment(identifier)?.right;
          return roles.testAround(identifier) === test && !(value && isNew(value));
        })
      );
    },
  };
}

module.exports = { createResets };
