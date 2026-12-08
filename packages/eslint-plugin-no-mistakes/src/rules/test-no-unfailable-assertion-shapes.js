"use strict";

const { memberName } = require("./test-message-expect");
const {
  hasOptionalChainInReceiver,
  resolveConstNoChain,
} = require("./test-no-unfailable-assertion-ast");

function numericLiteralValue(node, context) {
  const current = resolveConstNoChain(node, context);
  if (current?.type === "Literal") {
    return typeof current.value === "number" || typeof current.value === "bigint"
      ? current.value
      : null;
  }
  if (
    current?.type === "UnaryExpression" &&
    (current.operator === "-" || current.operator === "+")
  ) {
    const arg = resolveConstNoChain(current.argument, context);
    if (arg?.type !== "Literal") return null;
    if (typeof arg.value === "number") return current.operator === "-" ? -arg.value : +arg.value;
    if (typeof arg.value === "bigint" && current.operator === "-") return -arg.value;
  }
  return null;
}

function nonNegativeBoundProperty(assertion, context) {
  if (
    assertion.asyncModifier ||
    assertion.matcherArgs.length !== 1 ||
    assertion.matcherArgs[0].type === "SpreadElement"
  ) {
    return null;
  }
  const bound = numericLiteralValue(assertion.matcherArgs[0], context);
  if (bound === null) return null;
  const unfailable = assertion.negated
    ? (assertion.matcher === "toBeLessThan" && bound <= 0) ||
      (assertion.matcher === "toBeLessThanOrEqual" && bound < 0)
    : (assertion.matcher === "toBeGreaterThanOrEqual" && bound <= 0) ||
      (assertion.matcher === "toBeGreaterThan" && bound < 0);
  if (!unfailable) return null;

  const actualNode = resolveConstNoChain(assertion.actual, context);
  if (actualNode?.type !== "MemberExpression" || hasOptionalChainInReceiver(actualNode)) {
    return null;
  }
  const property = memberName(actualNode);
  return property === "length" || property === "size" ? property : null;
}

function findValueShapeDiagnostic(assertion, context, isEnabled) {
  if (isEnabled("non-negative-bound")) {
    const property = nonNegativeBoundProperty(assertion, context);
    if (property) return { messageId: "non-negative-bound", extra: { property } };
  }
  return null;
}

module.exports = { findValueShapeDiagnostic };
