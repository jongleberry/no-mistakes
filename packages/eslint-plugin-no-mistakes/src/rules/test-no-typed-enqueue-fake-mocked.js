"use strict";

const { unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");
const { memberPropertyName } = require("./logical-call");

const MOCK_BEHAVIOR_METHODS = new Set([
  "mockImplementation",
  "mockImplementationOnce",
  "withImplementation",
  "mockReturnThis",
  "mockReturnValue",
  "mockReturnValueOnce",
  "mockThrow",
  "mockThrowOnce",
  "mockResolvedValue",
  "mockResolvedValueOnce",
  "mockRejectedValue",
  "mockRejectedValueOnce",
]);

const MOCK_CHAIN_ONLY_METHODS = new Set(["mockClear", "mockReset", "mockName"]);

function isMockBehaviorMethod(name) {
  return MOCK_BEHAVIOR_METHODS.has(name);
}

function isChainedIntoBehaviorCall(callNode) {
  let current = unwrapTransparentParent(callNode);
  while (current?.parent?.type === "MemberExpression") {
    const member = current.parent;
    if (member.object !== current || member.computed) return false;
    const callee = unwrapTransparentParent(member);
    const outer = callee.parent;
    if (outer?.type !== "CallExpression" || outer.callee !== callee) return false;
    const method = memberPropertyName(member);
    if (MOCK_BEHAVIOR_METHODS.has(method)) return true;
    if (!MOCK_CHAIN_ONLY_METHODS.has(method)) return false;
    current = unwrapTransparentParent(outer);
  }
  return false;
}

function findMockedCall(expr, context, seen = new Set()) {
  const current = unwrapExpression(expr);
  if (current?.type === "Identifier") {
    const init = stableConstInitializer(current, context, seen);
    return init ? findMockedCall(init, context, seen) : null;
  }
  if (current?.type !== "CallExpression") return null;
  const callee = unwrapExpression(current.callee);
  if (callee?.type !== "MemberExpression" || callee.computed) return null;
  const method = memberPropertyName(callee);
  if (method === "mocked") {
    return { call: current, callee, argument: unwrapExpression(current.arguments[0]) };
  }
  if (MOCK_BEHAVIOR_METHODS.has(method) || MOCK_CHAIN_ONLY_METHODS.has(method)) {
    return findMockedCall(callee.object, context, seen);
  }
  return null;
}

module.exports = { findMockedCall, isChainedIntoBehaviorCall, isMockBehaviorMethod };
