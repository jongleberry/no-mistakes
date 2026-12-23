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
function staticNumber(node, context, seen = new Set()) {
  const value = unwrapExpression(node);
  if (value?.type === "Literal") return typeof value.value === "number" ? value.value : null;
  if (value?.type === "Identifier")
    return staticNumber(stableConstInitializer(value, context, seen), context, seen);
  if (value?.type !== "BinaryExpression" || !Object.hasOwn(OPERATIONS, value.operator)) return null;
  // Each operand follows its own names, so `SECOND * SECOND` is not a cycle.
  const left = staticNumber(value.left, context, new Set(seen));
  const right = staticNumber(value.right, context, new Set(seen));
  return left === null || right === null ? null : OPERATIONS[value.operator](left, right);
}

module.exports = { staticNumber };
