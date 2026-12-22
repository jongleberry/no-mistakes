"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const {
  isReassigned,
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { logicalCall } = require("./module-mock-helpers");

const MUTATING_METHODS = new Set([
  "push",
  "pop",
  "shift",
  "unshift",
  "splice",
  "reverse",
  "sort",
  "fill",
  "copyWithin",
]);

function createPromisifyResolver(context, execMatcher, promisifyMatcher) {
  function isPromisifyCallee(expr, seen = new Set()) {
    const node = unwrapSequence(expr);
    if (!node) return false;
    if (promisifyMatcher.resolveCallTarget({ type: "CallExpression", callee: node, arguments: [] }))
      return true;
    const init = stableConstInitializer(node, context, seen);
    return init ? isPromisifyCallee(init, seen) : false;
  }

  function isPromisifiedLauncher(expr, seen = new Set()) {
    const node = unwrapSequence(expr);
    if (!node) return false;
    if (node.type === "CallExpression") {
      if (!isPromisifyCallee(node.callee)) return false;
      const arg = node.arguments[0];
      if (!arg || arg.type === "SpreadElement") return false;
      return Boolean(
        execMatcher.resolveCallTarget({ type: "CallExpression", callee: arg, arguments: [] }),
      );
    }
    const init = stableConstInitializer(node, context, seen);
    return init ? isPromisifiedLauncher(init, seen) : false;
  }

  return function resolvePromisifiedCall(node) {
    if (node?.type !== "CallExpression") return null;
    if (isPromisifiedLauncher(node.callee)) return { arguments: node.arguments };
    const invoked = logicalCall(node, (callee) => isPromisifiedLauncher(callee));
    if (!invoked) return null;
    return isPromisifiedLauncher(invoked.callee) ? { arguments: invoked.arguments } : null;
  };
}

function isArrayMutated(variable) {
  for (const ref of variable.references) {
    if (ref.init) continue;
    if (ref.isWrite()) return true;
    const parent = ref.identifier.parent;
    if (!parent || parent.type !== "MemberExpression" || parent.object !== ref.identifier) continue;
    const grand = parent.parent;
    if (!grand) continue;
    const name = memberPropertyName(parent);
    if (
      (grand.type === "AssignmentExpression" && grand.left === parent) ||
      (grand.type === "UpdateExpression" && grand.argument === parent)
    ) {
      if (parent.computed || name === "length") return true;
    }
    if (grand.type === "CallExpression" && grand.callee === parent && MUTATING_METHODS.has(name)) {
      return true;
    }
  }
  return false;
}

function resolveArrayArg(node, context, seen = new Set()) {
  const expr = unwrapExpression(node);
  if (expr?.type === "ArrayExpression") return expr;
  if (expr?.type !== "Identifier") return null;
  const variable = resolveVariable(expr, context);
  if (!variable || seen.has(variable) || variable.defs.length !== 1 || isReassigned(expr, context))
    return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.parent?.kind !== "const" || !def.node.init) return null;
  if (isArrayMutated(variable)) return null;
  seen.add(variable);
  return resolveArrayArg(def.node.init, context, seen);
}

module.exports = { createPromisifyResolver, resolveArrayArg };
