"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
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

// Array elements are the values `for...of` binds. Any other iterable is a safe
// local or other-library value, or unknown. An SDK instance is not its elements.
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

function objectPattern(node) {
  let current = node;
  while (current?.type === "AssignmentPattern") current = current.left;
  return current?.type === "ObjectPattern" ? current : null;
}

function forOfBinding(statement, context, modules, classify) {
  const left = statement.left;
  const pattern = objectPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return null;
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (origin.status === OTHER) return null;
  return { pattern, status: origin.status };
}

module.exports = { forOfBinding };
