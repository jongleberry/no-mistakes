"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { isExternalBinding } = require("./openai-chat-origin");
const { arrayExpression, arraySlot, stableVariable } = require("./openai-chat-array");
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
  const array = arrayExpression(node, context);
  if (!array) return null;
  return elementOrigin(array, context, modules, new Set(), classify);
}

function bindingOrigin(values, { context, modules, classify }) {
  let acc = null;
  for (const value of values) {
    if (value === undefined) return unknown();
    const origin = value ? classify(value, context, modules) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc ?? other();
}

function arrayRow(value, { context, modules, classify }) {
  if (!value) return value;
  const array = arrayExpression(value, context);
  if (array) return array;
  return classify(value, context, modules).status === UNKNOWN ? undefined : null;
}

function collectArrayBindings(pattern, rows, tools, bindings, start = 0) {
  for (const [index, element] of pattern.elements.entries()) {
    const nested = bindingPattern(element?.type === "RestElement" ? element.argument : element);
    if (!nested) continue;
    const offset = start + index;
    if (element.type === "RestElement") {
      if (nested.type === "ArrayPattern")
        collectArrayBindings(nested, rows, tools, bindings, offset);
      continue;
    }
    const values = rows.map((row) => {
      if (!row) return row;
      const value = arraySlot(row, offset);
      return value === null && element.type === "AssignmentPattern" ? element.right : value;
    });
    if (nested.type === "ArrayPattern") {
      collectArrayBindings(
        nested,
        values.map((value) => arrayRow(value, tools)),
        tools,
        bindings,
      );
      continue;
    }
    const origin = bindingOrigin(values, tools);
    if (origin.status !== OTHER) bindings.push({ pattern: nested, ...origin });
  }
}

function forOfBindings(statement, context, modules, classify) {
  const left = statement.left;
  const pattern = bindingPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return [];
  if (pattern.type === "ArrayPattern") {
    const array = arrayExpression(statement.right, context);
    if (array) {
      const tools = { context, modules, classify };
      const rows = array.elements.map((value) =>
        value?.type === "SpreadElement" ? undefined : arrayRow(value, tools),
      );
      const bindings = [];
      collectArrayBindings(pattern, rows, tools, bindings);
      return bindings;
    }
    if (pattern.elements.some((element) => bindingPattern(element)?.type === "ArrayPattern")) {
      return [{ pattern, ...unknown() }];
    }
  }
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (origin.status === OTHER) return [];
  // An array pattern on a known client does not read that client.
  if (pattern.type === "ArrayPattern" && origin.status !== UNKNOWN) return [];
  return [{ pattern, ...origin }];
}

module.exports = {
  arrayElementOrigin,
  arrayExpression,
  bindingPattern,
  elementOrigin,
  forOfBindings,
  nestedObjectPatterns,
  patternSegment,
};
