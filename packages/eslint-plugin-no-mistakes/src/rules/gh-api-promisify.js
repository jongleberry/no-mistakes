"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const {
  isReassigned,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { logicalCall } = require("./module-mock-helpers");

const WRAPPER_TYPES = new Set([
  "TSAsExpression",
  "TSSatisfiesExpression",
  "TSNonNullExpression",
  "TSTypeAssertion",
  "ParenthesizedExpression",
]);

function unwrapToCallArg(node) {
  let current = node;
  while (current?.parent && WRAPPER_TYPES.has(current.parent.type)) {
    current = current.parent;
  }
  return current;
}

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

function hasOnlyLauncherReads(variable, isLauncherArg) {
  for (const ref of variable.references) {
    if (ref.init) continue;
    if (ref.isWrite()) return false;
    if (!isLauncherArg(ref.identifier)) return false;
  }
  return true;
}

function isPlainArgument(node) {
  const slot = unwrapToCallArg(node);
  return slot.parent?.type === "CallExpression" && slot.parent.arguments.includes(slot);
}

// A spread, element write or method call can supply a method outside the literal.
function isWholeArgv(array, context) {
  const slot = unwrapToCallArg(array);
  const parent = slot.parent;
  if (parent.type !== "VariableDeclarator") {
    return (
      isPlainArgument(slot) ||
      parent.type === "ReturnStatement" ||
      parent.type === "ExpressionStatement"
    );
  }
  if (parent.id.type !== "Identifier") return false;
  const variable = resolveVariable(parent.id, context);
  return variable?.defs.length === 1 && hasOnlyLauncherReads(variable, isPlainArgument);
}

function resolveArrayArg(node, context, isLauncherArg) {
  const expr = unwrapExpression(node);
  if (expr?.type === "ArrayExpression") return expr;
  if (expr?.type !== "Identifier") return null;
  const variable = resolveVariable(expr, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(expr, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.parent?.kind !== "const" || !def.node.init) return null;
  if (def.parent.parent?.type === "ExportNamedDeclaration") return null;
  if (!hasOnlyLauncherReads(variable, isLauncherArg)) return null;
  const init = unwrapExpression(def.node.init);
  return init?.type === "ArrayExpression" ? init : null;
}

module.exports = { createPromisifyResolver, isWholeArgv, resolveArrayArg, unwrapToCallArg };
