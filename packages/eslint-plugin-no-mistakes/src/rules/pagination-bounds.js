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
// static dotted paths. A trailing () selects a direct helper in unverified mode.
function createBounds({
  bounds = ["limit"],
  rowProperties = [],
  literalFetchSizes = false,
  checkUnverifiedLengths = false,
}) {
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
      const call = unwrapExpression(node);
      if (checkUnverifiedLengths && call?.type === "CallExpression") {
        const callee = unwrapExpression(call.callee);
        if (callee.type === "Identifier" && paths.has(callee.name + "()")) {
          return { kind: "helper", node: call };
        }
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

// Member writes through a binding: `a.b = v`, `a.b += v`, `a.b++`, `delete a.b`.
// Each entry holds the written member node and its assignment, when it has one.
function memberWrites(variable) {
  const writes = [];
  for (const { identifier } of variable?.references ?? []) {
    let node = identifier;
    while (node.parent?.type === "MemberExpression" && node.parent.object === node) {
      node = node.parent;
      const parent = node.parent;
      const assigned = parent?.type === "AssignmentExpression" && parent.left === node;
      const updated = parent?.type === "UpdateExpression" && parent.argument === node;
      const deleted =
        parent?.type === "UnaryExpression" &&
        parent.operator === "delete" &&
        parent.argument === node;
      if (assigned || updated || deleted) {
        writes.push({ target: node, assignment: assigned ? parent : null });
      }
    }
  }
  return writes;
}

// True when `path` is `written` itself or lives below it (`options` covers `options.limit`).
function coversPath(written, path) {
  return written !== null && path !== null && (written === path || path.startsWith(`${written}.`));
}

module.exports = {
  coversPath,
  createBounds,
  memberWrites,
  positiveInteger,
  rootIdentifier,
  sameBound,
  staticPath,
};
