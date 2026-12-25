"use strict";

const {
  findContainingFunction,
  findContainingRoot,
  isFunction,
  isTransparentExpression,
  traverse,
} = require("./async-ast");
const { findVariable } = require("./async-target-bindings");

const ALWAYS_RUN_CHILDREN = new Set([
  "AwaitExpression",
  "BlockStatement",
  "ExpressionStatement",
  "ReturnStatement",
  "SequenceExpression",
]);
const PATTERN_PARTS = new Set(["ArrayPattern", "ObjectPattern", "Property", "RestElement"]);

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

// The places that name this function, other than its declaration.
function referencesTo(fn, context) {
  const id = fn.id ?? fn.parent.id;
  if (id?.type !== "Identifier") return [];
  const variable = findVariable(context.sourceCode.getScope(fn), id.name);
  return (variable?.references ?? []).map(({ identifier }) => identifier);
}

// Finds when the hooks of a file reset a variable.
function createResetTimes(context, roles) {
  const firstReturn = createFirstReturn(context);

  // The file or the suite whose every test this hook call runs for, or null.
  function hookRoot(call) {
    const root = findContainingRoot(call);
    if (isFunction(root) && !roles.registrations(root).some(({ role }) => role === "suite"))
      return null;
    return alwaysRuns(call, root, firstReturn) ? root : null;
  }

  // The hooks in which this write certainly resets the variable, with what they run for.
  function resetHooks({ identifier }, variable) {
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
      .map(({ call, role }) => ({ hook, role, root: hookRoot(call) }))
      .filter(({ root }) => root);
  }

  // Every call that names this function: its registrations and any other call.
  function callsWith(fn) {
    const registered = roles.registrations(fn).filter(({ role }) => role);
    if (registered.length === 0) return [];
    const others = referencesTo(fn, context).map((identifier) => identifier.parent);
    return [
      ...registered.map(({ call }) => call),
      ...others.filter(({ type }) => type === "CallExpression"),
    ];
  }

  // Does this node run only inside one of `parts`? A function that is passed by name runs where
  // it is registered, so each of those places counts, not the place of its text.
  function runsInside(node, parts, seen = new Set()) {
    if (parts.some((part) => contains(part, node))) return true;
    const fn = findContainingFunction(node);
    if (!fn) return false;
    // A suite that registers itself runs where its other registrations are.
    if (seen.has(fn)) return true;
    const calls = callsWith(fn);
    if (calls.length === 0) return runsInside(fn, parts, seen);
    const within = new Set([...seen, fn]);
    return calls.every((call) => runsInside(call, parts, within));
  }

  // When the variable is reset for every test that uses it: "before" it, "after" it, or not at
  // all. One suite can hold every use, or each suite that uses the variable has its own hook.
  function resetTimes(writes, variable) {
    const hooks = writes.flatMap((write) => resetHooks(write, variable));
    return ["before", "after"].filter((role) => {
      const parts = hooks.flatMap((item) => (item.role === role ? [item.root, item.hook] : []));
      return (
        parts.length > 0 &&
        variable.references.every(({ identifier, init }) => init || runsInside(identifier, parts))
      );
    });
  }

  return resetTimes;
}

module.exports = { createResetTimes, plainAssignment, referencesTo };
