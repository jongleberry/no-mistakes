"use strict";

const { unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");

// A static path is an identifier or a chain of non-computed members: `options.limit`.
function staticPath(node) {
  const expression = unwrapExpression(node);
  if (expression?.type === "Identifier") return expression.name;
  if (expression?.type !== "MemberExpression") return null;
  const object = staticPath(expression.object);
  if (object === null) return null;
  if (!expression.computed && expression.property.type === "Identifier") {
    return `${object}.${expression.property.name}`;
  }
  if (
    expression.computed &&
    expression.property.type === "Literal" &&
    typeof expression.property.value === "string"
  ) {
    return `${object}.${expression.property.value}`;
  }
  return null;
}

function rootIdentifier(node) {
  let current = unwrapExpression(node);
  while (current?.type === "MemberExpression") current = unwrapExpression(current.object);
  return current?.type === "Identifier" ? current : null;
}

function positiveInteger(node) {
  const expression = unwrapExpression(node);
  return expression?.type === "Literal" &&
    Number.isInteger(expression.value) &&
    expression.value > 0
    ? expression.value
    : null;
}

// Describes the configured page bounds. `bounds` entries are exact identifiers or
// static dotted paths; `literalFetchSizes` additionally accepts a positive integer.
function createBounds({ bounds = ["limit"], rowProperties = [], literalFetchSizes = false }) {
  const paths = new Set(bounds);
  const rows = new Set(rowProperties);
  return {
    rows,
    // Returns a descriptor for a bound-shaped operand, or null.
    match(node) {
      const path = staticPath(node);
      if (path !== null && paths.has(path)) {
        return { kind: "path", path, node: unwrapExpression(node) };
      }
      const value = literalFetchSizes ? positiveInteger(node) : null;
      return value === null ? null : { kind: "literal", value, node: unwrapExpression(node) };
    },
  };
}

// True when `node` reads the same bound as `bound` (same path, same root binding, or same number).
function sameBound(node, bound, context) {
  const expression = unwrapExpression(node);
  if (bound.kind === "literal") return positiveInteger(expression) === bound.value;
  if (staticPath(expression) !== bound.path) return false;
  const left = rootIdentifier(expression);
  const right = rootIdentifier(bound.node);
  return resolveVariable(left, context) === resolveVariable(right, context);
}

module.exports = { createBounds, positiveInteger, rootIdentifier, sameBound, staticPath };
