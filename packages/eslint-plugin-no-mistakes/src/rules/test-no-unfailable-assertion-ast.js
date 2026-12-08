"use strict";

const { propertyName } = require("./test-message-expect");
const { literalString } = require("./module-mock-helpers");
const { resolveVariable } = require("./test-no-shared-state-aliases");
const { immutableConstDef } = require("./test-no-unfailable-assertion-assertions");

const NO_CHAIN_TRANSPARENT = new Set([
  "ParenthesizedExpression",
  "TSNonNullExpression",
  "TSAsExpression",
  "TSTypeAssertion",
  "TSSatisfiesExpression",
  "TSInstantiationExpression",
  "TypeCastExpression",
]);

function unwrapNoChain(node) {
  let current = node;
  while (current && NO_CHAIN_TRANSPARENT.has(current.type)) {
    current = current.expression;
  }
  return current;
}

function resolveConstNoChain(node, context, seen = new Set()) {
  let current = unwrapNoChain(node);
  while (current?.type === "Identifier" && !seen.has(current.name)) {
    const decl = immutableConstDef(current, context);
    if (decl?.id.type !== "Identifier") break;
    seen.add(current.name);
    current = unwrapNoChain(decl.init);
  }
  return current;
}

function hasOptionalChainInReceiver(node) {
  let current = unwrapNoChain(node);
  while (current?.type === "MemberExpression" || current?.type === "CallExpression") {
    if (current.optional) return true;
    current = unwrapNoChain(current.type === "MemberExpression" ? current.object : current.callee);
  }
  return current?.type === "ChainExpression";
}

const NON_NULLISH_TYPES = new Set([
  "TemplateLiteral",
  "ArrayExpression",
  "ObjectExpression",
  "NewExpression",
  "ArrowFunctionExpression",
  "FunctionExpression",
  "ClassExpression",
]);

function isUnshadowedGlobal(node, name, context) {
  return (
    node?.type === "Identifier" &&
    node.name === name &&
    !resolveVariable(node, context)?.defs.length
  );
}

function nullishKind(node, context) {
  const current = resolveConstNoChain(node, context);
  if (!current) return null;
  if (current.type === "Literal") return current.value === null ? "null" : null;
  if (current.type === "UnaryExpression" && current.operator === "void") return "undefined";
  return isUnshadowedGlobal(current, "undefined", context) ? "undefined" : null;
}

function isNullishValue(node, context) {
  return nullishKind(node, context) !== null;
}

function isKnownNonNullish(node, context) {
  const current = resolveConstNoChain(node, context);
  if (!current) return false;
  if (current.type === "Literal") return current.value !== null;
  if (current.type === "UnaryExpression") return current.operator !== "void";
  return NON_NULLISH_TYPES.has(current.type);
}

function hasPriorReference(node, context) {
  if (node?.type !== "Identifier") return false;
  const refs = resolveVariable(node, context)?.references;
  return Boolean(
    refs?.some(
      (ref) => !ref.init && ref.identifier !== node && ref.identifier.range[0] < node.range[0],
    ),
  );
}

function hasObjectOptionExcluding(call, excludedKeys) {
  if (call.arguments.some((arg) => arg.type === "SpreadElement")) return false;
  if (call.arguments.length <= 1) return true;
  const opts = unwrapNoChain(call.arguments[1]);
  if (opts?.type !== "ObjectExpression") return false;
  return opts.properties.every((prop) => {
    if (prop.type !== "Property") return false;
    const key = prop.computed ? literalString(prop.key) : propertyName(prop.key);
    return Boolean(key) && !excludedKeys.has(key);
  });
}

function primitiveLiteralKey(node, context) {
  const cur = unwrapNoChain(node);
  if (!cur) return null;
  if (cur.type === "Literal" && !cur.regex) {
    if (cur.value === null) return "null";
    if (typeof cur.bigint === "string") return `bigint:${cur.bigint}`;
    return `${typeof cur.value}:${String(cur.value)}`;
  }
  if (cur.type === "TemplateLiteral" && cur.expressions.length === 0) {
    return `string:${cur.quasis[0]?.value.cooked ?? ""}`;
  }
  if (cur.type === "UnaryExpression") {
    if ((cur.operator === "-" || cur.operator === "+") && cur.argument?.type === "Literal") {
      if (typeof cur.argument.value === "number") {
        const num = cur.operator === "-" ? -cur.argument.value : cur.argument.value;
        return `number:${Object.is(num, -0) ? "-0" : String(num)}`;
      }
      if (typeof cur.argument.bigint === "string" && cur.operator === "-") {
        return `bigint:-${cur.argument.bigint}`;
      }
    }
    if (cur.operator === "void" && primitiveLiteralKey(cur.argument, context) !== null) {
      return "undefined";
    }
  }
  if (isUnshadowedGlobal(cur, "undefined", context)) return "undefined";
  return null;
}

module.exports = {
  hasObjectOptionExcluding,
  hasOptionalChainInReceiver,
  hasPriorReference,
  isKnownNonNullish,
  isNullishValue,
  isUnshadowedGlobal,
  nullishKind,
  primitiveLiteralKey,
  resolveConstNoChain,
  unwrapNoChain,
};
