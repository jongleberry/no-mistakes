"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveRuntimeVariable } = require("./async-target-bindings");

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

module.exports = { isAwaited, parentMap };
