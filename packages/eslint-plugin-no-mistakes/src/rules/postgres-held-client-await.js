"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { calleeName } = require("./postgres-held-client-calls");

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

const COMBINATORS = new Set(["all", "allSettled", "race"]);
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

function isAwaited(node, parents) {
  let current = node;
  const seen = new Set();
  while (current && !seen.has(current)) {
    seen.add(current);
    const parent = parents.get(current);
    if (!parent) return false;
    if (parent.type === "AwaitExpression") return true;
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
    if (parent.type === "ArrayExpression" && combinatorAwaited(parent, parents)) return true;
    return false;
  }
  return false;
}

function combinatorAwaited(array, parents) {
  const call = parents.get(array);
  if (call?.type !== "CallExpression" || !call.arguments?.includes(array)) return false;
  if (!COMBINATORS.has(calleeName(call.callee))) return false;
  return isAwaited(call, parents);
}

module.exports = { isAwaited, parentMap };
