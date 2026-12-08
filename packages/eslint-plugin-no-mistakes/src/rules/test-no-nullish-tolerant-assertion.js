"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction } = require("./async-ast");
const {
  canonicalPath,
  parseAssertion,
  samePath,
} = require("./test-no-unfailable-assertion-assertions");
const {
  hasPriorReference,
  isKnownNonNullish,
  isNullishValue,
  nullishKind,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");
const {
  isConstructedInstanceof,
  isResolvesNotToThrow,
  isSameCallAssertion,
} = require("./test-no-nullish-tolerant-assertion-calls");

const RULE_ID = "test-no-nullish-tolerant-assertion";
const EQUALITY_MATCHERS = new Set(["toBe", "toEqual", "toStrictEqual"]);

const MESSAGES = {
  "nullish-membership":
    "Assertion accepts a nullish fallback alongside concrete values, so a missing result still passes. Assert the expected outcome directly instead.",
  "nullish-disjunction":
    "Assertion disjunction passes whenever the checked value is nullish. Assert the concrete expected value or branch explicitly instead.",
  "constructed-instanceof":
    "Assertion cannot fail: a freshly constructed instance always satisfies this instanceof check. Assert on behavior or values returned by the code under test instead.",
  "resolves-not-to-throw":
    "'.resolves.not.toThrow()' always passes when the resolved value is not a function; it only checks that the promise resolves. Assert on the resolved value (for example '.resolves.toBeUndefined()') or side effect instead.",
  "same-call":
    "Assertion compares the same call against itself. If verifying memoization, suppress with a reason; otherwise compare against an independent expected value.",
};

const RULE_META = {
  type: "problem",
  docs: {
    description: "disallow nullish-tolerant and other opt-in syntactic weak assertions",
    recommended: false,
  },
  schema: [],
  messages: MESSAGES,
};

function isNullishMembership(assertion, context) {
  if (
    assertion.negated ||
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

function findSyncMessageId(assertion, context) {
  if (isNullishMembership(assertion, context)) return "nullish-membership";
  if (isNullishDisjunction(assertion, context)) return "nullish-disjunction";
  if (isConstructedInstanceof(assertion, context)) return "constructed-instanceof";
  if (isSameCallAssertion(assertion, context)) return "same-call";
  return null;
}

function createVisitor(context) {
  const suppressed = ruleSuppression(context, RULE_ID, { requireReason: true });
  return {
    CallExpression(node) {
      const assertion = parseAssertion(node, context, false);
      if (!assertion || assertion.asyncModifier === "rejects") return;
      const messageId =
        assertion.asyncModifier === "resolves"
          ? isResolvesNotToThrow(assertion, context)
            ? "resolves-not-to-throw"
            : null
          : findSyncMessageId(assertion, context);
      if (messageId && !suppressed(node)) {
        context.report({ node, messageId });
      }
    },
  };
}

module.exports = rule(RULE_META, createVisitor);
