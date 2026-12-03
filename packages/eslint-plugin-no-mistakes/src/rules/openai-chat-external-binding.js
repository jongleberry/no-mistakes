"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable, staticImportSource } = require("./async-target-bindings");
const { requireFact, resolveModuleBinding } = require("./module-binding");
const { singleInit } = require("./openai-chat-callable");
const {
  MAX_DEPTH,
  UNKNOWN,
  combineTraces,
  declarationKey,
  leaf,
  other,
  step,
  unknown,
} = require("./openai-chat-path");
const { propertyBlocked } = require("./openai-chat-writes");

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

function loopIterable(def) {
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
  return unwrapSequence(unwrapExpression(loop.right));
}

function externalLoopBinding(iterable, context, modules, remaining) {
  const callHop = Number(iterable?.type === "CallExpression");
  let binding = callHop ? unwrapExpression(iterable.callee) : iterable;
  const budget = { remaining: remaining - callHop };
  while (binding?.type === "Identifier" && budget.remaining >= 0) {
    const source = resolveVariable(binding, context);
    const def = source?.defs[0];
    if (def?.type === "ImportBinding" || requireFact(def?.node?.init, context)) {
      const fact = resolveModuleBinding(binding, context, new Set(), budget);
      if (
        fact?.source &&
        fact.status !== "opaque" &&
        !modules.has(fact.source) &&
        !propertyBlocked(source, [], context)
      ) {
        return remaining - budget.remaining;
      }
      return null;
    }
    binding = unwrapSequence(unwrapExpression(singleInit(binding, context, source)));
    budget.remaining -= 1;
  }
  return null;
}

function loopArray(node, context, depth) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node) return null;
  if (depth > MAX_DEPTH) return { hitDepth: true };
  if (node.type === "ArrayExpression") return { node, depth };
  if (node.type !== "Identifier" || propertyBlocked(resolveVariable(node, context), [], context))
    return null;
  return loopArray(singleInit(node, context), context, depth + 1);
}

function traceLoopBinding(variable, iterable, context, modules, seen, depth, trace) {
  if (propertyBlocked(variable, [], context)) return leaf(unknown());
  const externalHops = externalLoopBinding(iterable, context, modules, MAX_DEPTH - depth);
  if (externalHops != null) return step(leaf(other()), externalHops);
  const literal = loopArray(iterable, context, depth);
  if (!literal) return leaf(unknown());
  if (literal.hitDepth) return leaf(unknown(), false, true);
  const next = new Set(seen).add(variable);
  let result = null;
  for (const element of literal.node.elements) {
    if (element?.type === "SpreadElement") return leaf(unknown());
    const origin = element
      ? step(trace(element, context, modules, next, literal.depth + 1), literal.depth + 1 - depth)
      : leaf(other());
    result = result ? combineTraces(result, origin) : origin;
    if (result.origin.status === UNKNOWN) break;
  }
  return result ?? leaf(other());
}

function externalSource(source, context) {
  return source === "external" || isExternalBinding(source, context);
}

function externalDestructureHops(node, def, context, modules, remaining) {
  const prop = def.name?.parent;
  if (prop?.type !== "Property" || prop.parent?.type !== "ObjectPattern" || prop.value !== def.name)
    return null;
  if (def.node?.id !== prop.parent || isReassigned(node, context)) return null;
  const name = declarationKey(prop, context);
  let init = unwrapSequence(unwrapExpression(def.node.init));
  for (let hops = 1; name != null && init?.type === "Identifier" && hops <= remaining; hops += 1) {
    const variable = resolveVariable(init, context);
    if (!variable || variable.defs.length !== 1 || propertyBlocked(variable, [name], context))
      return null;
    const source = staticImportSource(variable.defs[0]);
    if (source) return modules.has(source) ? null : hops;
    init = unwrapSequence(unwrapExpression(singleInit(init, context)));
  }
  return null;
}

module.exports = {
  externalDestructureHops,
  externalSource,
  isExternalBinding,
  loopIterable,
  traceLoopBinding,
};
