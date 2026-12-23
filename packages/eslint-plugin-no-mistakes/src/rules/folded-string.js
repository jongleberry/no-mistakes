"use strict";

const { unwrapSequence } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");

// The value of an expression written out of literals and `const` bindings of this
// file, or null when any part is unknown. With a `placeholder`, every template
// expression and every other unknown operand is that one placeholder instead, and
// literal braces are percent-encoded so literal text never reads as `{}`.
function foldString(node, context, placeholder = null) {
  return fold(node, { context, placeholder }, false, new Set());
}

function text(value, { placeholder }) {
  return placeholder === null ? value : value.replaceAll("{", "%7B").replaceAll("}", "%7D");
}

function fold(node, state, operand, seen) {
  const current = unwrapSequence(node);
  if (current?.type === "Literal") {
    if (typeof current.value === "string") return text(current.value, state);
    return typeof current.value === "number" ? current.value : null;
  }
  if (current?.type === "TemplateLiteral") return template(current, state, seen);
  if (current?.type === "BinaryExpression" && current.operator === "+") {
    return concatenation(current, state, seen);
  }
  // A path follows a `const` only when it is the whole argument.
  if (current?.type !== "Identifier" || (operand && state.placeholder !== null)) return null;
  const nested = new Set(seen);
  const init = stableConstInitializer(current, state.context, nested);
  return init ? fold(init, state, operand, nested) : null;
}

function template(node, state, seen) {
  let result = "";
  for (const [index, quasi] of node.quasis.entries()) {
    result += text(quasi.value.cooked ?? quasi.value.raw, state);
    if (index === node.expressions.length) break;
    const value = state.placeholder ?? fold(node.expressions[index], state, true, seen);
    if (value === null) return null;
    result += value;
  }
  return result;
}

function concatenation(node, state, seen) {
  const left = fold(node.left, state, true, seen);
  const right = fold(node.right, state, true, seen);
  if (left !== null && right !== null) return left + right;
  // Without a string on one side, `+` may be arithmetic: one unknown expression.
  if (typeof left !== "string" && typeof right !== "string") return null;
  return state.placeholder === null
    ? null
    : (left ?? state.placeholder) + (right ?? state.placeholder);
}

module.exports = { foldString };
