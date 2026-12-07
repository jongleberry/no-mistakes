"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const {
  combinatorCall,
  isPromiseCombinatorCall,
  storedPromiseTargets,
} = require("./postgres-held-client-promises");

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
  if (!isFunction(current) || current.generator) return null;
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

function combinatorAwaited(array, parents, context) {
  const call = combinatorCall(array, parents, TRANSPARENT, discardsValue);
  if (!call || !isPromiseCombinatorCall(call, context)) return false;
  return isAwaited(call, parents, context);
}

module.exports = { isAwaited, parentMap, storedPromiseTargets };
