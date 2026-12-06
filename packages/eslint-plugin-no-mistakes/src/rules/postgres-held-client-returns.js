"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { writtenBesides } = require("./postgres-held-client-bindings");

function currentClassify(node, context, env, seen) {
  return require("./postgres-held-client-classify").classify(node, context, env, seen);
}

function rangeInside(node, outer) {
  return Boolean(
    node?.range &&
    outer?.range &&
    node.range[0] >= outer.range[0] &&
    node.range[1] <= outer.range[1],
  );
}

function allocatedInFunction(kind, fn) {
  if (!kind.variable) return true;
  if (rangeInside(kind.key, fn)) return true;
  const defNode = kind.key?.defs?.[0]?.node ?? kind.variable?.defs?.[0]?.node;
  return rangeInside(defNode, fn);
}

function poolFromReturns(found, fn) {
  if (found.length === 0) return null;
  if (found.every((kind) => kind.kind === "param" && kind.index === found[0].index)) {
    return found[0];
  }
  if (found.every((kind) => kind.kind === "pool")) {
    if (found.every((kind) => allocatedInFunction(kind, fn))) return { kind: "pool", fresh: true };
    const key = found[0].key ?? found[0].variable;
    if (key && found.every((kind) => (kind.key ?? kind.variable) === key)) {
      return found[0];
    }
  }
  if (found.some((kind) => kind.kind === "pool" || kind.kind === "unknown")) {
    return { kind: "unknown", reason: "local-call" };
  }
  return null;
}

function returnsPool(fn, context, env) {
  if (!isFunction(fn)) return null;
  const cacheable = !env.paramExprs?.size;
  const cache = (env.returnsPoolCache ??= new WeakMap());
  if (cacheable && cache.has(fn)) return cache.get(fn);
  if (env.functionStack.has(fn)) {
    env.returnsPoolIncomplete ??= new Set();
    for (const frame of env.functionStack) env.returnsPoolIncomplete.add(frame);
    return null;
  }
  env.functionStack.add(fn);
  const prevUsed = env.usedHeldBindings;
  env.usedHeldBindings = false;
  try {
    const found = [];
    const consider = (expression) => {
      if (!expression) {
        found.push({ kind: "other" });
        return;
      }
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
      found.push(kind);
    };
    if (fn.body && fn.body.type !== "BlockStatement") {
      consider(fn.body);
    } else {
      const keys = context.sourceCode?.visitorKeys ?? {};
      const walk = (node) => {
        if (!node || (isFunction(node) && node !== fn)) return;
        if (node.type === "ReturnStatement") consider(node.argument);
        for (const key of keys[node.type] ?? []) {
          const value = node[key];
          if (Array.isArray(value)) value.forEach(walk);
          else if (value?.type) walk(value);
        }
      };
      walk(fn.body);
    }
    const result = poolFromReturns(found, fn);
    const incomplete = env.returnsPoolIncomplete?.delete(fn);
    if (!incomplete && cacheable && !env.usedHeldBindings) cache.set(fn, result);
    return result;
  } finally {
    env.usedHeldBindings = prevUsed || env.usedHeldBindings;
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
