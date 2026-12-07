"use strict";

const { returnValues } = require("./async-ast");
const { memberName } = require("./test-message-expect");
const { resolveVariable } = require("./test-no-shared-state-aliases");
const { canonicalPath, samePath } = require("./test-no-unfailable-assertion-assertions");
const {
  isUnshadowedGlobal,
  primitiveLiteralKey,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");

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

function localFunctionNode(node, context) {
  if (node?.type === "FunctionExpression" || node?.type === "ArrowFunctionExpression") return node;
  if (node?.type !== "Identifier") return null;
  const def = resolveVariable(node, context)?.defs[0];
  return def?.type === "FunctionName" ? def.node : null;
}

function isLocalFunction(node, context) {
  return Boolean(localFunctionNode(node, context));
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

function hasReplacementReturn(fnNode, context) {
  return returnValues(context, fnNode).some((arg) => {
    if (!arg) return false;
    const unwrapped = unwrapNoChain(arg);
    return unwrapped?.type !== "ThisExpression" && primitiveLiteralKey(unwrapped, context) === null;
  });
}

function hasOwnReplacementReturn(classNode, context) {
  const ctor = classNode.body?.body?.find(
    (el) => el.type === "MethodDefinition" && el.kind === "constructor" && !el.static,
  );
  return ctor?.value ? hasReplacementReturn(ctor.value, context) : false;
}

function isSymbolHasInstanceKey(node, context) {
  const key = unwrapNoChain(node);
  return (
    key?.type === "MemberExpression" &&
    isUnshadowedGlobal(unwrapNoChain(key.object), "Symbol", context) &&
    memberName(key) === "hasInstance"
  );
}

function hasOwnCustomHasInstance(classNode, context) {
  return Boolean(
    classNode.body?.body?.some(
      (el) =>
        el.static &&
        el.computed &&
        (el.type === "MethodDefinition" || el.type === "PropertyDefinition") &&
        isSymbolHasInstanceKey(el.key, context),
    ),
  );
}

function sameClassOrPath(left, right, context) {
  return left === right || samePath(canonicalPath(left, context), canonicalPath(right, context));
}

function classChainHasUnsafeOverride(classNode, context) {
  const seen = new Set();
  let cur = classNode;
  while (cur && !seen.has(cur)) {
    seen.add(cur);
    if (hasOwnReplacementReturn(cur, context) || hasOwnCustomHasInstance(cur, context)) {
      return true;
    }
    if (!cur.superClass) return false;
    const sup = resolveConstNoChain(cur.superClass, context);
    const nextClass = localClassNode(sup, context);
    if (nextClass) {
      cur = nextClass;
      continue;
    }
    const nextFn = localFunctionNode(sup, context);
    if (nextFn) {
      return hasReplacementReturn(nextFn, context);
    }
    return !looksLikeErrorCtor(sup);
  }
  return false;
}

function classExtendsMatch(classNode, expected, context) {
  const seen = new Set();
  let cur = classNode;
  while (cur && !seen.has(cur)) {
    seen.add(cur);
    if (hasOwnReplacementReturn(cur, context)) return false;
    if (!cur.superClass) return false;
    const sup = resolveConstNoChain(cur.superClass, context);
    if (!sup) return false;
    if (sameClassOrPath(sup, expected, context)) {
      const next = localClassNode(sup, context);
      if (next) return !classChainHasUnsafeOverride(next, context);
      const nextFn = localFunctionNode(sup, context);
      return !nextFn || !hasReplacementReturn(nextFn, context);
    }
    const nextLocal = localClassNode(sup, context);
    if (nextLocal) {
      cur = nextLocal;
      continue;
    }
    if (isLocalFunction(sup, context)) return false;
    return isUnshadowedGlobal(expected, "Error", context) && looksLikeErrorCtor(sup);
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
  const classNode = localClassNode(ctor, context);
  if (classNode) {
    if (sameClassOrPath(ctor, expected, context)) {
      return !classChainHasUnsafeOverride(classNode, context);
    }
    return classExtendsMatch(classNode, expected, context);
  }
  const fnNode = localFunctionNode(ctor, context);
  if (sameClassOrPath(ctor, expected, context)) {
    return !fnNode || !hasReplacementReturn(fnNode, context);
  }
  if (fnNode) return false;
  return isUnshadowedGlobal(expected, "Error", context) && looksLikeErrorCtor(ctor);
}

module.exports = { isConstructedInstanceof, isLocalFunction };
