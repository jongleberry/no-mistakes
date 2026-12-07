"use strict";

const { returnValues } = require("./async-ast");
const { memberName } = require("./test-message-expect");
const { moduleMember } = require("./test-no-wall-time-assertions-bindings");
const { canonicalPath, samePath } = require("./test-no-unfailable-assertion-assertions");
const {
  hasOptionalChainInReceiver,
  isUnshadowedGlobal,
  primitiveLiteralKey,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");
const {
  isConstructedInstanceof,
  isLocalFunction,
} = require("./test-no-unfailable-assertion-instanceof");

const SAME_CALL_MATCHERS = new Set(["toBe", "toEqual", "toStrictEqual"]);

function matchesResolvedValue(node, context, predicate) {
  const current = resolveConstNoChain(node, context);
  if (current?.type !== "CallExpression") return false;
  const callee = unwrapNoChain(current.callee);
  if (
    callee?.type === "MemberExpression" &&
    isUnshadowedGlobal(unwrapNoChain(callee.object), "Promise", context) &&
    memberName(callee) === "resolve" &&
    current.arguments.length >= 1
  ) {
    return predicate(current.arguments[0], context);
  }
  if (
    (callee?.type === "ArrowFunctionExpression" || callee?.type === "FunctionExpression") &&
    callee.async
  ) {
    if (callee.body?.type !== "BlockStatement") return predicate(callee.body, context);
    const values = returnValues(context, callee);
    return values.length > 0 && values.every((value) => value && predicate(value, context));
  }
  return false;
}

function isSyntacticFunctionOrError(node, context) {
  const resolved = resolveConstNoChain(node, context);
  if (!resolved) return false;
  return (
    resolved.type === "NewExpression" ||
    resolved.type === "ArrowFunctionExpression" ||
    resolved.type === "FunctionExpression" ||
    isLocalFunction(resolved, context)
  );
}

function isResolvesNotToThrow(assertion, context) {
  if (
    assertion.asyncModifier !== "resolves" ||
    !assertion.negated ||
    (assertion.matcher !== "toThrow" && assertion.matcher !== "toThrowError")
  ) {
    return false;
  }
  const source = moduleMember(unwrapNoChain(assertion.expectCall.callee), context)?.source;
  if (source === "@jest/globals") {
    return matchesResolvedValue(
      assertion.actual,
      context,
      (val, ctx) => primitiveLiteralKey(val, ctx) !== null,
    );
  }
  return !matchesResolvedValue(assertion.actual, context, isSyntacticFunctionOrError);
}

function sameCallArg(leftArg, rightArg, context) {
  if (leftArg.type === "SpreadElement" || rightArg.type === "SpreadElement") return false;
  const leftKey = primitiveLiteralKey(leftArg, context);
  const rightKey = primitiveLiteralKey(rightArg, context);
  if (leftKey !== null && rightKey !== null) return leftKey === rightKey;
  return samePath(canonicalPath(leftArg, context), canonicalPath(rightArg, context));
}

function isSameCallAssertion(assertion, context) {
  if (
    assertion.negated ||
    assertion.asyncModifier ||
    !SAME_CALL_MATCHERS.has(assertion.matcher) ||
    assertion.matcherArgs.length !== 1 ||
    assertion.matcherArgs[0].type === "SpreadElement"
  ) {
    return false;
  }
  let left = unwrapNoChain(assertion.actual);
  let right = unwrapNoChain(assertion.matcherArgs[0]);
  if ((left?.type === "AwaitExpression") !== (right?.type === "AwaitExpression")) return false;
  if (left?.type === "AwaitExpression") {
    left = unwrapNoChain(left.argument);
    right = unwrapNoChain(right.argument);
  }
  if (left?.type !== "CallExpression" || right?.type !== "CallExpression") return false;
  if (hasOptionalChainInReceiver(left) || hasOptionalChainInReceiver(right)) return false;
  if (!samePath(canonicalPath(left.callee, context), canonicalPath(right.callee, context))) {
    return false;
  }
  return (
    left.arguments.length === right.arguments.length &&
    left.arguments.every((arg, index) => sameCallArg(arg, right.arguments[index], context))
  );
}

function findCallShapeDiagnostic(assertion, context, isEnabled) {
  if (isEnabled("constructed-instanceof") && isConstructedInstanceof(assertion, context)) {
    return { messageId: "constructed-instanceof", extra: {} };
  }
  if (isEnabled("resolves-not-to-throw") && isResolvesNotToThrow(assertion, context)) {
    return { messageId: "resolves-not-to-throw", extra: {} };
  }
  if (isEnabled("same-call") && isSameCallAssertion(assertion, context)) {
    return { messageId: "same-call", extra: {} };
  }
  return null;
}

module.exports = { findCallShapeDiagnostic };
