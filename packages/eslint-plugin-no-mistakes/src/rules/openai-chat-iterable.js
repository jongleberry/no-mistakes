"use strict";

const { traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const { constString, localCallable } = require("./openai-chat-origin");
const { OTHER, UNKNOWN, merge, other, unknown } = require("./openai-chat-path");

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

// `for...of` binds elements. A generator's elements are its yields, not its
// return value. An SDK instance is not itself a list of elements.
function yieldedOrigin(node, context, modules, seen, classify) {
  const local = localCallable(unwrap(node.callee), context);
  if (local?.kind !== "function" || !local.node.generator) return null;
  if (seen.has(local.node) || local.node.body?.type !== "BlockStatement") return unknown();
  const next = new Set(seen);
  next.add(local.node);
  const values = [];
  let delegated = false;
  traverse(
    context,
    local.node.body,
    (child) => {
      if (child.type !== "YieldExpression") return;
      if (child.delegate) delegated = true;
      else values.push(child.argument || null);
    },
    local.node,
  );
  if (delegated) return unknown();
  if (values.length === 0) return other();
  let acc = null;
  for (const value of values) {
    const origin = value ? classify(value, context, modules, next) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

function returnedElements(node, context, modules, seen, classify) {
  const local = localCallable(unwrap(node.callee), context);
  if (!local || local.kind !== "function" || local.node.generator) return null;
  if (seen.has(local.node)) return unknown();
  const next = new Set(seen);
  next.add(local.node);
  if (local.node.body?.type !== "BlockStatement") {
    return elementOrigin(local.node.body, context, modules, next, classify);
  }
  const values = [];
  traverse(
    context,
    local.node.body,
    (child) => {
      if (child.type === "ReturnStatement") values.push(child.argument || null);
    },
    local.node,
  );
  if (values.length === 0) return null;
  let acc = null;
  for (const value of values) {
    const origin = value ? elementOrigin(value, context, modules, next, classify) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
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
  if (node.type === "CallExpression") {
    const yielded = yieldedOrigin(node, context, modules, seen, classify);
    if (yielded) return yielded;
    const returned = returnedElements(node, context, modules, seen, classify);
    if (returned) return returned;
  }
  if (node.type === "ConditionalExpression") {
    const next = new Set(seen);
    next.add(node);
    return merge(
      elementOrigin(node.consequent, context, modules, next, classify),
      elementOrigin(node.alternate, context, modules, next, classify),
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

function forOfBinding(statement, context, modules, classify) {
  const left = statement.left;
  const pattern = bindingPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return null;
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (origin.status === OTHER) return null;
  // The pattern matches each element. An array pattern on a known client does not read that client.
  if (pattern.type === "ArrayPattern" && origin.status !== UNKNOWN) return null;
  return { pattern, status: origin.status, segments: origin.segments };
}

module.exports = {
  bindingPattern,
  elementOrigin,
  forOfBinding,
  nestedObjectPatterns,
  patternSegment,
};
