"use strict";

const { isFunction } = require("./async-ast");
const { memberName } = require("./test-message-expect");
const { canonicalPath, samePath } = require("./test-no-unfailable-assertion-assertions");
const {
  hasOptionalChainInReceiver,
  hasPriorReference,
  isKnownNonNullish,
  isNullishValue,
  nullishKind,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");

const EQUALITY_MATCHERS = new Set(["toBe", "toEqual", "toStrictEqual"]);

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

function isNullishMembership(assertion, context) {
  if (
    assertion.negated ||
    assertion.asyncModifier ||
    (assertion.matcher !== "toContain" && assertion.matcher !== "toContainEqual") ||
    assertion.matcherArgs.length !== 1 ||
    assertion.matcherArgs[0].type === "SpreadElement"
  ) {
    return false;
  }
  if (hasPriorReference(unwrapNoChain(assertion.actual), context)) return false;
  const actualNode = resolveConstNoChain(assertion.actual, context);
  if (actualNode?.type !== "ArrayExpression") return false;
  const expectedArg = assertion.matcherArgs[0];
  if (isKnownNonNullish(expectedArg, context)) return false;
  let hasNull = false;
  let hasUndefined = false;
  let hasNonNullish = false;
  for (const element of actualNode.elements) {
    if (!element || element.type === "SpreadElement") return false;
    const kind = nullishKind(element, context);
    if (kind === "null") hasNull = true;
    else if (kind === "undefined") hasUndefined = true;
    else hasNonNullish = true;
  }
  if (!hasNonNullish || (!hasNull && !hasUndefined)) return false;
  const argKind = nullishKind(expectedArg, context);
  return !argKind || (argKind === "null" ? hasNull : hasUndefined);
}

function isTruthyBooleanAssertion(assertion, context) {
  if (assertion.asyncModifier) return false;
  if (!assertion.negated && assertion.matcher === "toBeTruthy") return true;
  if (assertion.negated && assertion.matcher === "toBeFalsy") return true;
  if (
    EQUALITY_MATCHERS.has(assertion.matcher) &&
    assertion.matcherArgs.length === 1 &&
    assertion.matcherArgs[0].type !== "SpreadElement"
  ) {
    const expected = resolveConstNoChain(assertion.matcherArgs[0], context);
    if (expected?.type === "Literal" && typeof expected.value === "boolean") {
      return expected.value === !assertion.negated;
    }
  }
  return false;
}

function flattenLogicalOr(node, context) {
  const current = resolveConstNoChain(node, context);
  if (current?.type === "LogicalExpression" && current.operator === "||") {
    return [
      ...flattenLogicalOr(current.left, context),
      ...flattenLogicalOr(current.right, context),
    ];
  }
  return [current];
}

function typeofTarget(expr, other, context) {
  const unwrappedExpr = unwrapNoChain(expr);
  const unwrappedOther = resolveConstNoChain(other, context);
  if (
    unwrappedExpr?.type === "UnaryExpression" &&
    unwrappedExpr.operator === "typeof" &&
    unwrappedOther?.type === "Literal" &&
    unwrappedOther.value === "undefined"
  ) {
    return canonicalPath(unwrappedExpr.argument, context);
  }
  return null;
}

function nullishCheckTarget(branch, context) {
  const current = unwrapNoChain(branch);
  if (current?.type !== "BinaryExpression") return null;
  if (current.operator !== "===" && current.operator !== "==") return null;
  const typeofLeft = typeofTarget(current.left, current.right, context);
  if (typeofLeft) return typeofLeft;
  const typeofRight = typeofTarget(current.right, current.left, context);
  if (typeofRight) return typeofRight;
  if (isNullishValue(current.right, context)) return canonicalPath(current.left, context);
  if (isNullishValue(current.left, context)) return canonicalPath(current.right, context);
  return null;
}

function branchReferencesTarget(node, target, context, root = node) {
  if (!node || (node !== root && isFunction(node))) return false;
  if (samePath(canonicalPath(node, context), target)) return true;
  for (const key of context.sourceCode.visitorKeys[node.type] || []) {
    if (node.type === "MemberExpression" && key === "property" && !node.computed) continue;
    if (node.type === "Property" && key === "key" && !node.computed && !node.shorthand) continue;
    const value = node[key];
    if (Array.isArray(value)) {
      if (
        value.some((child) => child?.type && branchReferencesTarget(child, target, context, root))
      ) {
        return true;
      }
    } else if (value?.type && branchReferencesTarget(value, target, context, root)) {
      return true;
    }
  }
  return false;
}

function isNullishDisjunction(assertion, context) {
  if (!isTruthyBooleanAssertion(assertion, context)) return false;
  const root = resolveConstNoChain(assertion.actual, context);
  if (root?.type !== "LogicalExpression" || root.operator !== "||") return false;
  const branches = flattenLogicalOr(root, context);
  const nullishTargets = branches.map((branch) => nullishCheckTarget(branch, context));
  return nullishTargets.some(
    (target, idx) =>
      target &&
      branches.some(
        (branch, otherIdx) =>
          otherIdx !== idx &&
          (!nullishTargets[otherIdx] || !samePath(nullishTargets[otherIdx], target)) &&
          branchReferencesTarget(branch, target, context),
      ),
  );
}

function findValueShapeDiagnostic(assertion, context, isEnabled) {
  if (isEnabled("non-negative-bound")) {
    const property = nonNegativeBoundProperty(assertion, context);
    if (property) return { messageId: "non-negative-bound", extra: { property } };
  }
  if (isEnabled("nullish-membership") && isNullishMembership(assertion, context)) {
    return { messageId: "nullish-membership", extra: {} };
  }
  if (isEnabled("nullish-disjunction") && isNullishDisjunction(assertion, context)) {
    return { messageId: "nullish-disjunction", extra: {} };
  }
  return null;
}

module.exports = { findValueShapeDiagnostic };
