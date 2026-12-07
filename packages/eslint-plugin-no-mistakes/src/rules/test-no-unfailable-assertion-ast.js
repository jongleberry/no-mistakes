"use strict";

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

function isNullishValue(node, context) {
  const current = resolveConstNoChain(node, context);
  if (!current) return false;
  if (current.type === "Literal") return current.value === null;
  if (current.type === "UnaryExpression" && current.operator === "void") return true;
  if (current.type === "Identifier" && current.name === "undefined") {
    return !resolveVariable(current, context)?.defs.length;
  }
  return false;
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

module.exports = {
  hasOptionalChainInReceiver,
  hasPriorReference,
  isNullishValue,
  resolveConstNoChain,
  unwrapNoChain,
};
