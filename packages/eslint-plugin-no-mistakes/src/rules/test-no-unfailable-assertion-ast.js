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

<<<<<<< HEAD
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

<<<<<<< HEAD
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

module.exports = {
  hasObjectOptionExcluding,
  hasOptionalChainInReceiver,
  hasPriorReference,
  isKnownNonNullish,
  isNullishValue,
  isUnshadowedGlobal,
  nullishKind,
  resolveConstNoChain,
  unwrapNoChain,
};
