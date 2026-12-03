"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { arrayContainer } = require("./openai-chat-array");
const { isExternalBinding } = require("./openai-chat-origin");
const {
  MAX_DEPTH,
  OTHER,
  UNKNOWN,
  computedName,
  merge,
  other,
  pathOf,
  unknown,
} = require("./openai-chat-path");
const { propertyBlocked } = require("./openai-chat-writes");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}
function nestedObjectPatterns(pattern, found = []) {
  while (pattern?.type === "AssignmentPattern") pattern = pattern.left;
  if (pattern?.type === "ObjectPattern") found.push(pattern);
  else if (pattern?.type === "ArrayPattern") {
    for (const element of pattern.elements) nestedObjectPatterns(element, found);
  } else if (pattern?.type === "RestElement") nestedObjectPatterns(pattern.argument, found);
  return found;
}

function memberIterableOrigin(node, context, modules, seen, classify, depth = 0) {
  const root = unwrap(pathOf(node, context, false).root);
  const target = root?.type === "NewExpression" ? root.callee : root;
  return isExternalBinding(target, context, depth) &&
    classify(node, context, modules, seen, depth + 1).status === OTHER
    ? other()
    : unknown();
}

function elementOrigin(node, context, modules, seen, classify, depth = 0) {
  node = unwrap(node);
  if (!node || seen.has(node) || depth > MAX_DEPTH) return unknown();
  if (
    (node.type === "CallExpression" ||
      node.type === "Identifier" ||
      node.type === "NewExpression") &&
    isExternalBinding(node.type === "NewExpression" ? node.callee : node, context, depth) &&
    classify(node, context, modules, seen, depth + 1).status === OTHER
  ) {
    if (node.type === "Identifier" && propertyBlocked(resolveVariable(node, context), [], context))
      return unknown();
    return other();
  }
  if (node.type === "Identifier") {
    const variable = stableVariable(node, context);
    if (variable && propertyBlocked(variable, [], context)) return unknown();
    const binding = resolveModuleBinding(node, context, new Set(), {
      remaining: MAX_DEPTH - depth,
    });
    if (binding) {
      const origin = classify(node, context, modules, seen, depth + 1);
      return origin.status === OTHER ? other() : unknown();
    }
    const init = variable?.defs[0].node.init;
    if (init)
      return elementOrigin(init, context, modules, new Set(seen).add(node), classify, depth + 1);
  }
  if (node.type === "AwaitExpression") {
    return elementOrigin(node.argument, context, modules, seen, classify, depth + 1);
  }
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const next = new Set(seen).add(node);
    const left = node.type === "ConditionalExpression" ? node.consequent : node.left;
    const right = node.type === "ConditionalExpression" ? node.alternate : node.right;
    return merge(
      elementOrigin(left, context, modules, next, classify, depth + 1),
      elementOrigin(right, context, modules, next, classify, depth + 1),
    );
  }
  if (node.type === "MemberExpression")
    return memberIterableOrigin(node, context, modules, seen, classify, depth);
  if (node.type !== "ArrayExpression") return unknown();
  if (node.elements.length === 0) return other();
  const next = new Set(seen).add(node);
  let acc = null;
  for (const element of node.elements) {
    if (!element || element.type === "SpreadElement") return unknown();
    const origin = classify(element, context, modules, next, depth + 1);
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

function bindingPattern(node) {
  while (node?.type === "AssignmentPattern") node = node.left;
  return node?.type === "ObjectPattern" || node?.type === "ArrayPattern" ? node : null;
}

function patternSegment(prop, context) {
  if (!prop.computed) {
    if (prop.key.type === "Identifier") return prop.key.name;
    const value = prop.key.type === "Literal" ? prop.key.value : null;
    return typeof value === "string" || typeof value === "number" || typeof value === "bigint"
      ? String(value)
      : null;
  }
  return computedName(prop.key, context);
}

function arrayElementOrigin(node, context, modules, classify) {
  const container = arrayContainer(node, context);
  if (!container) return null;
  if (container.variables.some((v) => propertyBlocked(v, [], context))) return unknown();
  return elementOrigin(container.array, context, modules, new Set(), classify);
}

module.exports = {
  arrayElementOrigin,
  bindingPattern,
  elementOrigin,
  nestedObjectPatterns,
  patternSegment,
};
