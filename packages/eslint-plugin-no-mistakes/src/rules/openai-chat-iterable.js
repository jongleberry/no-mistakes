"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const { resolveModuleBinding } = require("./module-binding");
const { isExternalBinding } = require("./openai-chat-origin");
const { propertyBlocked } = require("./openai-chat-writes");
const {
  MAX_DEPTH,
  OTHER,
  SDK,
  UNKNOWN,
  constString,
  merge,
  other,
  pathOf,
  unknown,
} = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function stableInit(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  if (propertyBlocked(variable, [], context)) return null;
  return def.node.init ?? null;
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
  const peeled = pathOf(node, context, false);
  const root = unwrap(peeled.root);
  const target =
    root?.type === "NewExpression" || root?.type === "CallExpression" ? unwrap(root.callee) : root;
  const targetRoot =
    target?.type === "MemberExpression" ? pathOf(target, context, false).root : target;
  const binding =
    targetRoot?.type === "Identifier"
      ? resolveModuleBinding(targetRoot, context, new Set(), { remaining: MAX_DEPTH - depth })
      : null;
  if (binding) {
    const origin = classify(node, context, modules, seen, depth + 1);
    return origin.status === OTHER ? other() : unknown();
  }
  return unknown();
}

function elementOrigin(node, context, modules, seen, classify, depth = 0) {
  node = unwrap(node);
  if (!node || seen.has(node) || depth > MAX_DEPTH) return unknown();
  if (
    (node.type === "CallExpression" || node.type === "Identifier") &&
    isExternalBinding(node, context, depth) &&
    classify(node, context, modules, seen, depth + 1).status === OTHER
  ) {
    if (node.type === "Identifier" && propertyBlocked(resolveVariable(node, context), [], context))
      return unknown();
    return other();
  }
  if (node.type === "Identifier") {
    const init = stableInit(node, context);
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
  const property = unwrapExpression(prop.key);
  const literal = literalString(property);
  if (literal != null) return literal;
  const value = property?.type === "Literal" ? property.value : null;
  if (typeof value === "number" || typeof value === "boolean" || typeof value === "bigint")
    return String(value);
  return constString(property, context);
}

function arrayExpression(node, context, seen, depth = 0) {
  node = unwrap(node);
  if (!node || seen.has(node) || depth > MAX_DEPTH) return null;
  if (node.type === "ArrayExpression") return node;
  const init = node.type === "Identifier" ? stableInit(node, context) : null;
  return init ? arrayExpression(init, context, new Set(seen).add(node), depth + 1) : null;
}

function arrayElementOrigin(node, context, modules, classify) {
  const array = arrayExpression(node, context, new Set());
  if (!array) return null;
  return elementOrigin(array, context, modules, new Set(), classify);
}

function forOfBinding(statement, context, modules, classify) {
  const left = statement.left;
  const pattern = bindingPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return null;
  if (pattern.type === "ArrayPattern") {
    if (pattern.elements.some((element) => bindingPattern(element)?.type === "ArrayPattern")) {
      return { pattern, status: UNKNOWN, segments: [] };
    }
    const outer = arrayExpression(statement.right, context, new Set());
    if (outer) {
      if (outer.elements.length === 0) return { pattern, status: OTHER, segments: [] };
      let acc = null;
      for (const row of outer.elements) {
        if (!row || row.type === "SpreadElement") return { pattern, status: UNKNOWN, segments: [] };
        const origin = arrayElementOrigin(row, context, modules, classify) || unknown();
        acc = acc ? merge(acc, origin) : origin;
        if (acc.status === UNKNOWN) return { pattern, status: UNKNOWN, segments: [] };
      }
      return { pattern, status: acc.status, segments: acc.segments };
    }
  }
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (pattern.type === "ArrayPattern" && origin.status === SDK) return null;
  return { pattern, status: origin.status, segments: origin.segments };
}

module.exports = {
  arrayElementOrigin,
  arrayExpression,
  bindingPattern,
  elementOrigin,
  forOfBinding,
  nestedObjectPatterns,
  patternSegment,
};
