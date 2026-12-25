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
const { canRunBefore } = require("./test-no-shared-state-order");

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

// Where the first `return` of each function or file ends, so that each is walked once.
function createFirstReturn(context) {
  const ends = new WeakMap();
  return (root) => {
    if (ends.has(root)) return ends.get(root);
    let end = Infinity;
    traverse(context, root, (item) => {
      if (item.type === "ReturnStatement") end = Math.min(end, item.range[1]);
    });
    ends.set(root, end);
    return end;
  };
}

// Does every run of `root`, a function or the file, reach the node: no branch, loop, catch or
// earlier return?
function alwaysRuns(node, root, firstReturn) {
  for (let child = node; child.parent !== root; child = child.parent)
    if (!runsWithParent(child.parent, child)) return false;
  return firstReturn(root) > node.range[0];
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
  const firstReturn = createFirstReturn(context);
  // What a variable's references say is the same for every statement that changes it.
  const facts = new Map();

  // Does this hook run for every test that uses the variable? It stands at the top of the file,
  // or of a suite that holds every use.
  function runsForEveryUse(call, hook, variable) {
    const root = findContainingRoot(call);
    if (isFunction(root) && !roles.registrations(root).some(({ role }) => role === "suite"))
      return false;
    return (
      alwaysRuns(call, root, firstReturn) &&
      variable.references.every(
        ({ identifier, init }) => init || contains(root, identifier) || contains(hook, identifier),
      )
    );
  }

  // When this write resets the variable for every test: "before" it, "after" it, or not at all.
  function resetTimes({ identifier }, variable) {
    const assignment = plainAssignment(identifier);
    const hook = assignment && findContainingFunction(assignment);
    if (!hook) return [];
    // Asked first: a test also writes the variable, and needs none of the work below.
    const hooks = roles
      .registrations(hook)
      .filter(({ role }) => role === "before" || role === "after");
    if (hooks.length === 0 || !alwaysRuns(assignment, hook, firstReturn)) return [];
    // `list = list.concat(x)` keeps the old state.
    if (readsVariable(assignment, variable, hook, context)) return [];
    return hooks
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

  function factsOf(variable) {
    const known = facts.get(variable);
    if (known) return known;
    // A scope manager without `scope.set.get` can give a variable without references.
    const writes = (variable.references ?? []).filter((ref) => ref.isWrite() && !ref.init);
    const times = writes.flatMap((write) => resetTimes(write, variable));
    const found = { variable, writes, times, held: new Map() };
    facts.set(variable, found);
    return found;
  }

  // The uses of the variable, by the test that holds them, or null outside every test.
  function usesByTest({ variable }) {
    const uses = new Map();
    for (const reference of variable.references) {
      if (reference.init) continue;
      const owner = roles.testAround(reference.identifier);
      if (!uses.has(owner)) uses.set(owner, []);
      uses.get(owner).push(reference);
    }
    return uses;
  }

  // Do the uses that `owner` holds keep the values of the variable new and to themselves?
  function keepsAll(found, owner, shallow) {
    const key = shallow ? "shallow" : "deep";
    if (!found.held.has(owner)) found.held.set(owner, {});
    const held = found.held.get(owner);
    held[key] ??= (found.uses.get(owner) ?? []).every((reference) => {
      const { identifier } = reference;
      if (reference.isWrite()) {
        const assignment = plainAssignment(identifier);
        return Boolean(assignment) && isNew(assignment.right);
      }
      return Boolean(owner) && (shallow || keepsNew(identifier));
    });
    return held[key];
  }

  // Is every value that the variable can hold in this test new, and used only by the test?
  function holdsNewValues(found, segments, test) {
    const { init } = found.variable.defs[0].node;
    // With `afterEach` alone, the first test gets the value from the declaration.
    if (!found.times.includes("before") && init && !isNew(init)) return false;
    found.uses ??= usesByTest(found);
    const shallow = segments.length === 0;
    return keepsAll(found, null, shallow) && keepsAll(found, test, shallow);
  }

  // Non-new writes in one test. Built once, so judging each change stays linear in the file.
  function writesIn(found, test) {
    if (!found.byTest) {
      found.byTest = new Map();
      for (const write of found.writes) {
        const assignment = plainAssignment(write.identifier);
        const value = assignment?.right;
        if (value && isNew(value)) continue;
        const owner = roles.testAround(write.identifier);
        const item = { node: assignment ?? write.identifier };
        const bucket = found.byTest.get(owner);
        if (bucket) bucket.push(item);
        else found.byTest.set(owner, [item]);
      }
    }
    return found.byTest.get(test) ?? [];
  }

  function findReset(name, change) {
    const variable = findVariable(context.sourceCode.getScope(change), name);
    const found = variable && factsOf(variable);
    return { test: found?.times.length > 0 && roles.testAround(change), found };
  }

  return {
    // Is this write in a test undone before another test can see it? `segments` holds the keys
    // from the variable to the changed object, or is null when the variable itself is assigned.
    covers(name, segments, change) {
      const { test, found } = findReset(name, change);
      if (!test) return false;
      return segments === null || holdsNewValues(found, segments, test);
    },
    // Does a reset hide a write that can put a shared object in the variable before this change?
    hidesSharedValue(name, change) {
      const { test, found } = findReset(name, change);
      if (!test) return false;
      return writesIn(found, test).some(({ node }) => canRunBefore(node, change, test));
    },
  };
}

module.exports = { createResets };
