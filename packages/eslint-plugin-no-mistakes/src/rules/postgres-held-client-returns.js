"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { writtenBesides } = require("./postgres-held-client-bindings");

function currentClassify(node, context, env, seen) {
  return require("./postgres-held-client-classify").classify(node, context, env, seen);
}

function poolFromReturns(found) {
  if (found.length === 0) return null;
  if (found.every((kind) => kind.kind === "param" && kind.index === found[0].index))
    return found[0];
  if (found.every((kind) => kind.kind === "pool" && !kind.variable)) {
    return { kind: "pool", fresh: true };
  }
  const variable = found[0].variable;
  if (
    found.every((kind) => kind.kind === "pool") &&
    variable &&
    found.every((kind) => kind.variable === variable)
  ) {
    return found[0];
  }
  return { kind: "unknown", reason: "local-call" };
}

function returnsInFinalizer(node, keys) {
  if (!node || isFunction(node)) return false;
  if (node.type === "ReturnStatement") return true;
  return (keys[node.type] ?? []).some((key) => {
    const value = node[key];
    return Array.isArray(value)
      ? value.some((child) => returnsInFinalizer(child, keys))
      : returnsInFinalizer(value?.type ? value : null, keys);
  });
}

function returnsPool(fn, context, env) {
  if (!isFunction(fn) || env.functionStack.has(fn)) return null;
  env.functionStack.add(fn);
  try {
    const found = [];
    const consider = (expression) => {
      const value = unwrapExpression(expression);
      if (value?.type === "Identifier") {
        const variable = resolveVariable(value, context);
        const index = variable ? parameterIndex(fn, variable) : -1;
        if (index >= 0) {
          found.push(
            writtenBesides(variable, value)
              ? { kind: "unknown", reason: "reassigned" }
              : { kind: "param", index },
          );
          return;
        }
      }
      const kind = currentClassify(expression, context, env, new Set());
      if (kind.kind === "pool") found.push(kind);
    };
    if (fn.body && fn.body.type !== "BlockStatement") {
      consider(fn.body);
    } else {
      const keys = context.sourceCode?.visitorKeys ?? {};
      const walk = (node) => {
        if (!node || (isFunction(node) && node !== fn)) return;
        if (node.type === "ReturnStatement" && node.argument) consider(node.argument);
        if (node.type === "TryStatement" && returnsInFinalizer(node.finalizer, keys)) {
          found.push({ kind: "unknown", reason: "finally-return" });
        }
        for (const key of keys[node.type] ?? []) {
          const value = node[key];
          if (Array.isArray(value)) value.forEach(walk);
          else if (value?.type) walk(value);
        }
      };
      walk(fn.body);
    }
    return poolFromReturns(found);
  } finally {
    env.functionStack.delete(fn);
  }
}

function parameterIndex(fn, variable) {
  const params = fn.params ?? [];
  for (let index = 0; index < params.length; index += 1) {
    let node = params[index];
    if (node?.type === "TSParameterProperty") node = node.parameter;
    if (node?.type === "AssignmentPattern") node = node.left;
    if (
      node?.type === "Identifier" &&
      variable.defs?.some((definition) => definition.name === node || definition.node === node)
    ) {
      return index;
    }
  }
  return -1;
}

module.exports = { returnsPool };
