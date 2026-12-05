"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveRuntimeVariable, resolveVariable } = require("./async-target-bindings");
const { writtenBesides } = require("./postgres-held-client-bindings");

const TRANSPARENT = new Set([
  "ChainExpression",
  "ConditionalExpression",
  "LogicalExpression",
  "ParenthesizedExpression",
  "SequenceExpression",
  "TSAsExpression",
  "TSInstantiationExpression",
  "TSNonNullExpression",
  "TSSatisfiesExpression",
  "TSTypeAssertion",
  "TypeCastExpression",
]);

const COMBINATORS = new Set(["all", "allSettled", "any", "race"]);
const THEN_METHODS = new Set(["catch", "finally", "then"]);

function parentMap(program, sourceCode) {
  const parents = new WeakMap();
  const keys = sourceCode?.visitorKeys ?? {};
  const walk = (node, parent) => {
    if (!node || typeof node.type !== "string") return;
    if (parent) parents.set(node, parent);
    for (const key of keys[node.type] ?? []) {
      const value = node[key];
      if (Array.isArray(value)) {
        for (const child of value) walk(child, node);
      } else walk(value, node);
    }
  };
  walk(program, null);
  return parents;
}

function discardsValue(parent, child) {
  if (parent.type === "SequenceExpression") return parent.expressions?.at(-1) !== child;
  if (parent.type === "ConditionalExpression") return parent.test === child;
  return parent.type === "LogicalExpression" && parent.operator === "&&" && parent.left === child;
}

function enclosingIifeCall(node, parents) {
  let current = parents.get(node);
  while (current && !isFunction(current)) {
    if (current.type === "ReturnStatement") {
      current = parents.get(current);
      continue;
    }
    if (TRANSPARENT.has(current.type) || current.type === "BlockStatement") {
      current = parents.get(current);
      continue;
    }
    return null;
  }
  if (!isFunction(current)) return null;
  let outer = parents.get(current);
  while (outer && TRANSPARENT.has(outer.type)) outer = parents.get(outer);
  if (outer?.type === "CallExpression" && unwrapExpression(outer.callee) === current) return outer;
  return null;
}

function isAwaited(node, parents, context) {
  let current = node;
  const seen = new Set();
  while (current && !seen.has(current)) {
    seen.add(current);
    const parent = parents.get(current);
    if (!parent) return false;
    if (parent.type === "AwaitExpression") return true;
    if (
      parent.type === "AssignmentExpression" &&
      parent.operator === "=" &&
      parent.right === current
    ) {
      current = parent;
      continue;
    }
    if (discardsValue(parent, current)) return false;
    if (TRANSPARENT.has(parent.type)) {
      current = parent;
      continue;
    }
    if (
      parent.type === "MemberExpression" &&
      parent.object === current &&
      THEN_METHODS.has(memberPropertyName(parent))
    ) {
      const call = parents.get(parent);
      if (call?.type === "CallExpression" && unwrapExpression(call.callee) === parent) {
        current = call;
        continue;
      }
    }
    if (parent.type === "ArrayExpression" && combinatorAwaited(parent, parents, context)) {
      return true;
    }
    if (parent.type === "ReturnStatement" || (isFunction(parent) && parent.body === current)) {
      const outerCall = enclosingIifeCall(current, parents);
      if (outerCall) {
        current = outerCall;
        continue;
      }
    }
    return false;
  }
  return false;
}

function globalPromise(node, context) {
  if (node?.type !== "Identifier" || node.name !== "Promise") return false;
  const variable = resolveRuntimeVariable(node, context);
  if (!variable || variable.defs.length === 0) return true;
  return variable.defs.every((definition) => definition.type === "ImplicitGlobalVariable");
}

function combinatorCall(array, parents) {
  let current = array;
  const seen = new Set();
  let parent = parents.get(current);
  while (parent && !seen.has(current) && TRANSPARENT.has(parent.type)) {
    if (discardsValue(parent, current)) return null;
    seen.add(current);
    current = parent;
    parent = parents.get(current);
  }
  if (parent?.type === "CallExpression" && parent.arguments?.includes(current)) return parent;
  return null;
}

function combinatorCalls(call, context) {
  const callee = unwrapExpression(call?.callee);
  if (callee?.type !== "MemberExpression" || !COMBINATORS.has(memberPropertyName(callee))) {
    return null;
  }
  if (!globalPromise(unwrapExpression(callee.object), context)) return null;
  const array = unwrapExpression(call.arguments?.[0]);
  if (array?.type !== "ArrayExpression") return null;
  const found = [];
  for (const element of array.elements ?? []) {
    const expr = unwrapExpression(element);
    if (expr?.type === "CallExpression") found.push(expr);
  }
  return found;
}

function combinatorAwaited(array, parents, context) {
  const call = combinatorCall(array, parents);
  if (!call) return false;
  const callee = unwrapExpression(call.callee);
  if (callee?.type !== "MemberExpression" || !COMBINATORS.has(memberPropertyName(callee))) {
    return false;
  }
  if (!globalPromise(unwrapExpression(callee.object), context)) return false;
  return isAwaited(call, parents, context);
}

function unwrapPromiseInit(expr, context) {
  const node = unwrapExpression(expr);
  if (node?.type !== "CallExpression") return [];
  return combinatorCalls(node, context) ?? [node];
}

function storedPromiseTargets(awaitNode, context) {
  const arg = unwrapExpression(awaitNode?.argument);
  if (arg?.type !== "Identifier") return null;
  const variable = resolveVariable(arg, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  if (!writtenBesides(variable, arg)) {
    const calls = unwrapPromiseInit(def.node.init, context);
    return calls.length ? { uncertain: false, calls } : null;
  }
  const calls = [...unwrapPromiseInit(def.node.init, context)];
  for (const ref of variable.references) {
    if (!ref.isWrite() || ref.init) continue;
    const assign = ref.identifier?.parent;
    if (assign?.type === "AssignmentExpression" && assign.left === ref.identifier) {
      calls.push(...unwrapPromiseInit(assign.right, context));
    }
  }
  return calls.length ? { uncertain: true, calls } : null;
}

module.exports = { isAwaited, parentMap, storedPromiseTargets };
