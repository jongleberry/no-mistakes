"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const { constString } = require("./openai-chat-origin");
const { OTHER, UNKNOWN, merge, other, unknown } = require("./openai-chat-path");
const { returnedElements, yieldedOrigin } = require("./openai-chat-yield");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function stableInit(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  return def.node.init ?? null;
}

function nestedObjectPatterns(pattern, found = []) {
  let current = pattern;
  while (current?.type === "AssignmentPattern") current = current.left;
  if (current?.type === "ObjectPattern") found.push(current);
  else if (current?.type === "ArrayPattern") {
    for (const element of current.elements) nestedObjectPatterns(element, found);
  } else if (current?.type === "RestElement") nestedObjectPatterns(current.argument, found);
  return found;
}

function elementOrigin(node, context, modules, seen, classify) {
  node = unwrap(node);
  if (!node || seen.has(node)) return unknown();
  if (node.type === "Identifier") {
    const init = stableInit(node, context);
    if (init) {
      const next = new Set(seen);
      next.add(node);
      return elementOrigin(init, context, modules, next, classify);
    }
  }
  if (node.type === "AwaitExpression") {
    return elementOrigin(node.argument, context, modules, seen, classify);
  }
  if (node.type === "CallExpression") {
    const yielded = yieldedOrigin(node, context, modules, seen, classify);
    if (yielded) return yielded;
    const returned = returnedElements(node, context, modules, seen, classify, elementOrigin);
    if (returned) return returned;
  }
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const next = new Set(seen);
    next.add(node);
    const left = node.type === "ConditionalExpression" ? node.consequent : node.left;
    const right = node.type === "ConditionalExpression" ? node.alternate : node.right;
    return merge(
      elementOrigin(left, context, modules, next, classify),
      elementOrigin(right, context, modules, next, classify),
    );
  }
  if (node.type !== "ArrayExpression") {
    const origin = classify(node, context, modules, seen);
    return origin.status === OTHER ? origin : unknown();
  }
  if (node.elements.length === 0) return other();
  const next = new Set(seen);
  next.add(node);
  let acc = null;
  for (const element of node.elements) {
    if (!element || element.type === "SpreadElement") return unknown();
    const origin = classify(element, context, modules, next);
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

function bindingPattern(node) {
  let current = node;
  while (current?.type === "AssignmentPattern") current = current.left;
  if (current?.type === "ObjectPattern" || current?.type === "ArrayPattern") return current;
  return null;
}

function patternSegment(prop, context) {
  if (!prop.computed) {
    if (prop.key.type === "Identifier") return prop.key.name;
    if (
      prop.key.type === "Literal" &&
      (typeof prop.key.value === "string" || typeof prop.key.value === "number")
    ) {
      return String(prop.key.value);
    }
    return undefined;
  }
  const property = unwrapExpression(prop.key);
  const literal = literalString(property);
  if (literal != null) return literal;
  if (
    property?.type === "Literal" &&
    (typeof property.value === "number" || typeof property.value === "boolean")
  ) {
    return String(property.value);
  }
  const resolved = constString(property, context);
  return resolved == null ? null : resolved;
}

function arrayExpression(node, context, seen) {
  node = unwrap(node);
  if (!node || seen.has(node)) return null;
  if (node.type === "ArrayExpression") return node;
  if (node.type !== "Identifier") return null;
  const init = stableInit(node, context);
  if (!init) return null;
  const next = new Set(seen);
  next.add(node);
  return arrayExpression(init, context, next);
}

function arrayElementOrigin(node, context, modules, classify) {
  const array = arrayExpression(node, context, new Set());
  if (!array) return null;
  return elementOrigin(array, context, modules, new Set(), classify);
}

function arrayDepth(pattern) {
  let depth = 1;
  for (const element of pattern.elements) {
    const nested = bindingPattern(element);
    if (nested?.type === "ArrayPattern") depth = Math.max(depth, 1 + arrayDepth(nested));
  }
  return depth;
}

function patternAtDepth(pattern, depth) {
  if (depth === 1) return pattern;
  for (const element of pattern.elements) {
    const nested = bindingPattern(element);
    if (nested?.type === "ArrayPattern") return patternAtDepth(nested, depth - 1);
  }
  return pattern;
}

function nestedArrayOrigin(node, depth, context, modules, classify) {
  const array = arrayExpression(node, context, new Set());
  if (!array || array.elements.length === 0) return null;
  let acc = null;
  for (const element of array.elements) {
    if (!element || element.type === "SpreadElement") return null;
    let origin = null;
    if (depth === 1) {
      const inner = arrayExpression(element, context, new Set());
      if (!inner) return null;
      origin = elementOrigin(inner, context, modules, new Set(), classify);
    } else {
      origin = nestedArrayOrigin(element, depth - 1, context, modules, classify);
      if (!origin) return null;
    }
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

function forOfBinding(statement, context, modules, classify) {
  const left = statement.left;
  const pattern = bindingPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return null;
  if (pattern.type === "ArrayPattern") {
    const depth = arrayDepth(pattern);
    const nested = nestedArrayOrigin(statement.right, depth, context, modules, classify);
    if (nested) {
      if (nested.status === OTHER) return null;
      const walked = depth === 1 ? pattern : patternAtDepth(pattern, depth);
      return { pattern: walked, status: nested.status, segments: nested.segments };
    }
    if (depth > 1 && !arrayExpression(statement.right, context, new Set())) {
      return { pattern, status: UNKNOWN, segments: [] };
    }
  }
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (origin.status === OTHER) return null;
  // An array pattern on a known client does not read that client.
  if (pattern.type === "ArrayPattern" && origin.status !== UNKNOWN) return null;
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
