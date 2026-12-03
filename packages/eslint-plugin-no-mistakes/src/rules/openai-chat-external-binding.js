"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { requireFact, resolveModuleBinding } = require("./module-binding");
const { MAX_DEPTH } = require("./openai-chat-path");
const { propertyBlocked, singleInit } = require("./openai-chat-writes");

function isExternalBinding(node, context, depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || depth > MAX_DEPTH) return false;
  if (node.type === "AwaitExpression") return isExternalBinding(node.argument, context, depth + 1);
  const budget = { remaining: MAX_DEPTH - depth };
  if (node.type === "ImportExpression" || resolveModuleBinding(node, context, new Set(), budget))
    return true;
  if (node.type === "MemberExpression") return isExternalBinding(node.object, context, depth + 1);
  if (node.type === "CallExpression" || node.type === "NewExpression")
    return isExternalBinding(node.callee, context, depth + 1);
  if (node.type !== "Identifier") return false;
  return isExternalBinding(singleInit(node, context), context, depth + 1);
}

function externalLoopBinding(variable, def, context, modules, remaining) {
  const declaration = def.node?.parent;
  const loop = declaration?.parent;
  if (
    def.type !== "Variable" ||
    def.node.id?.type !== "Identifier" ||
    loop?.type !== "ForOfStatement" ||
    loop.left !== declaration
  ) {
    return null;
  }
  const iterable = unwrapSequence(unwrapExpression(loop.right));
  if (iterable?.type !== "Identifier") return null;
  const source = resolveVariable(iterable, context);
  const sourceDef = source?.defs[0];
  if (sourceDef?.type !== "ImportBinding" && !requireFact(sourceDef?.node?.init, context))
    return null;
  const budget = { remaining };
  const fact = resolveModuleBinding(iterable, context, new Set(), budget);
  if (
    !fact?.source ||
    fact.status === "opaque" ||
    modules.has(fact.source) ||
    propertyBlocked(source, [], context) ||
    propertyBlocked(variable, [], context)
  ) {
    return null;
  }
  return remaining - budget.remaining;
}

module.exports = { externalLoopBinding, isExternalBinding };
