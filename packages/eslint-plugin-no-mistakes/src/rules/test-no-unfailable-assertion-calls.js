"use strict";

const { returnValues } = require("./async-ast");
const { memberName } = require("./test-message-expect");
const { resolveVariable } = require("./test-no-shared-state-aliases");
const { canonicalPath, samePath } = require("./test-no-unfailable-assertion-assertions");
const {
  hasOptionalChainInReceiver,
  isNullishValue,
  isUnshadowedGlobal,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");

const SAME_CALL_MATCHERS = new Set(["toBe", "toEqual", "toStrictEqual"]);
const BUILTIN_ERROR_NAMES = new Set([
  "Error",
  "TypeError",
  "RangeError",
  "ReferenceError",
  "SyntaxError",
  "URIError",
  "EvalError",
  "AggregateError",
  "DOMException",
]);

function localClassNode(node, context) {
  if (node?.type === "ClassExpression") return node;
  if (node?.type !== "Identifier") return null;
  const def = resolveVariable(node, context)?.defs[0];
  return def?.type === "ClassName" ? def.node : null;
}

function isLocalFunction(node, context) {
  if (node?.type === "FunctionExpression" || node?.type === "ArrowFunctionExpression") return true;
  return (
    node?.type === "Identifier" && resolveVariable(node, context)?.defs[0]?.type === "FunctionName"
  );
}

function looksLikeErrorCtor(node) {
  const name =
    node?.type === "Identifier"
      ? node.name
      : node?.type === "MemberExpression"
        ? memberName(node)
        : null;
  return Boolean(name && (BUILTIN_ERROR_NAMES.has(name) || /^[A-Z]\w*Error$/.test(name)));
}

function classExtendsMatch(classNode, expected, context) {
  const seen = new Set();
  for (let cur = classNode; cur && !seen.has(cur); cur = localClassNode(cur, context)) {
    seen.add(cur);
    if (!cur.superClass) return false;
    const sup = resolveConstNoChain(cur.superClass, context);
    if (!sup) return false;
    if (samePath(canonicalPath(sup, context), canonicalPath(expected, context))) return true;
    if (isUnshadowedGlobal(expected, "Error", context) && looksLikeErrorCtor(sup)) return true;
    cur = sup;
  }
  return false;
}

function isConstructedInstanceof(assertion, context) {
  if (
    assertion.negated ||
    assertion.asyncModifier ||
    assertion.matcher !== "toBeInstanceOf" ||
    assertion.matcherArgs.length !== 1 ||
    assertion.matcherArgs[0].type === "SpreadElement"
  ) {
    return false;
  }
  const actualNode = resolveConstNoChain(assertion.actual, context);
  if (actualNode?.type !== "NewExpression") return false;
  const ctor = resolveConstNoChain(actualNode.callee, context);
  const expected = resolveConstNoChain(assertion.matcherArgs[0], context);
  if (!ctor || !expected) return false;
  if (samePath(canonicalPath(ctor, context), canonicalPath(expected, context))) return true;
  const classNode = localClassNode(ctor, context);
  if (classNode) return classExtendsMatch(classNode, expected, context);
  if (isLocalFunction(ctor, context)) return false;
  return isUnshadowedGlobal(expected, "Error", context) && looksLikeErrorCtor(ctor);
}

function isSyntacticFunction(node, context) {
  const resolved = resolveConstNoChain(node, context);
  if (!resolved) return false;
  if (resolved.type === "ArrowFunctionExpression" || resolved.type === "FunctionExpression") {
    return true;
  }
  return isLocalFunction(resolved, context);
}

function resolvesToFunction(node, context) {
  const current = resolveConstNoChain(node, context);
  if (current?.type !== "CallExpression") return false;
  const callee = unwrapNoChain(current.callee);
  if (
    callee?.type === "MemberExpression" &&
    isUnshadowedGlobal(unwrapNoChain(callee.object), "Promise", context) &&
    memberName(callee) === "resolve" &&
    current.arguments.length >= 1
  ) {
    return isSyntacticFunction(current.arguments[0], context);
  }
  if (
    (callee?.type === "ArrowFunctionExpression" || callee?.type === "FunctionExpression") &&
    callee.async
  ) {
    if (callee.body?.type !== "BlockStatement") return isSyntacticFunction(callee.body, context);
    const values = returnValues(context, callee);
    return (
      values.length > 0 && values.every((value) => value && isSyntacticFunction(value, context))
    );
  }
  return false;
}

function isResolvesNotToThrow(assertion, context) {
  return (
    assertion.asyncModifier === "resolves" &&
    assertion.negated &&
    (assertion.matcher === "toThrow" || assertion.matcher === "toThrowError") &&
    !resolvesToFunction(assertion.actual, context)
  );
}

function primitiveLiteralKey(node, context) {
  const cur = resolveConstNoChain(node, context);
  if (!cur) return null;
  if (cur.type === "Literal" && !cur.regex) return `${typeof cur.value}:${String(cur.value)}`;
  if (cur.type === "TemplateLiteral" && !cur.expressions.length) {
    return `string:${cur.quasis[0].value.cooked}`;
  }
  if (cur.type === "UnaryExpression" && (cur.operator === "-" || cur.operator === "+")) {
    const arg = resolveConstNoChain(cur.argument, context);
    if (arg?.type === "Literal" && typeof arg.value === "number") {
      return `number:${String(cur.operator === "-" ? -arg.value : +arg.value)}`;
    }
    if (arg?.type === "Literal" && typeof arg.value === "bigint" && cur.operator === "-") {
      return `bigint:${String(-arg.value)}`;
    }
  }
  return isNullishValue(cur, context) ? "nullish:undefined" : null;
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
