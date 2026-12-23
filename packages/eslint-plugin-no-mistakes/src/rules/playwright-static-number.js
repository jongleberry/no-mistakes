"use strict";

const { unwrapExpression } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");

const OPERATIONS = {
  "*": (left, right) => left * right,
  "+": (left, right) => left + right,
  "-": (left, right) => left - right,
  "/": (left, right) => left / right,
};

// The number in `60_000`, `60 * 1000`, or a `const` of this file that holds one.
// `values` keeps each result, so a constant used many times is read once.
function staticNumber(node, context, values = new Map()) {
  const value = unwrapExpression(node);
  if (!value || values.has(value)) return values.get(value) ?? null;
  // A constant defined through itself has no value.
  values.set(value, null);
  const result = evaluate(value, context, values);
  values.set(value, result);
  return result;
}

function evaluate(value, context, values) {
  if (value.type === "Literal") return typeof value.value === "number" ? value.value : null;
  if (value.type === "Identifier")
    return staticNumber(stableConstInitializer(value, context, new Set()), context, values);
  if (value.type !== "BinaryExpression" || !Object.hasOwn(OPERATIONS, value.operator)) return null;
  const left = staticNumber(value.left, context, values);
  const right = staticNumber(value.right, context, values);
  return left === null || right === null ? null : OPERATIONS[value.operator](left, right);
}

module.exports = { staticNumber };
