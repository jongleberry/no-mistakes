"use strict";

const { unwrapExpression } = require("./async-ast");
const { canonicalValue, sameValue } = require("./test-no-unfailable-assertion-paths");

// `delete` changes its operand, so it is not on the list.
const PURE_UNARY = new Set(["-", "+", "!", "~", "typeof", "void"]);

// Only extend self-comparison when every possible branch is primitive.
// Comparing the binding as well as the operator keeps distinct constants distinct.
function repeatedPrimitive(left, right, context, isPrimitive) {
  left = unwrapExpression(left);
  right = unwrapExpression(right);
  if (left.type !== right.type) return false;
  const same = (a, b) => repeatedPrimitive(a, b, context, isPrimitive);
  const pair = (key) => same(left[key], right[key]);
  if (left.type === "ConditionalExpression")
    return pair("test") && pair("consequent") && pair("alternate");
  if (
    left.type === "LogicalExpression" ||
    (left.type === "BinaryExpression" && left.operator === "+")
  )
    return left.operator === right.operator && pair("left") && pair("right");
  if (left.type === "UnaryExpression" && PURE_UNARY.has(left.operator))
    return left.operator === right.operator && pair("argument");
  if (left.type === "TemplateLiteral")
    return (
      left.quasis.length === right.quasis.length &&
      left.quasis.every((quasi, i) => quasi.value.cooked === right.quasis[i].value.cooked) &&
      left.expressions.every((expression, i) => same(expression, right.expressions[i]))
    );
  // Awaiting a primitive gives it back, so it can be combined like the name alone.
  if (left.type === "AwaitExpression") {
    return unwrapExpression(left.argument).type === "Identifier" && pair("argument");
  }
  return (
    isPrimitive(left, context) &&
    isPrimitive(right, context) &&
    sameValue(canonicalValue(left, context), canonicalValue(right, context))
  );
}

// Two `await p` on one plain name are reported whatever `p` is. A lazy thenable runs on each await.
function repeatedAwait(left, right, context) {
  left = unwrapExpression(left);
  right = unwrapExpression(right);
  if (left.type !== "AwaitExpression" || right.type !== "AwaitExpression") return false;
  const first = unwrapExpression(left.argument);
  const second = unwrapExpression(right.argument);
  return (
    first.type === "Identifier" &&
    second.type === "Identifier" &&
    sameValue(canonicalValue(first, context), canonicalValue(second, context))
  );
}

function repeatedExpression(left, right, context, isPrimitive) {
  return (
    repeatedAwait(left, right, context) || repeatedPrimitive(left, right, context, isPrimitive)
  );
}

module.exports = { repeatedExpression };
