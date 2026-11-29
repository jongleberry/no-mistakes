"use strict";

const { unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { literalString, propertyName } = require("./logical-call");

const PATTERN_WRAPPERS = new Set([
  "ArrayPattern",
  "AssignmentPattern",
  "ObjectPattern",
  "Property",
  "RestElement",
]);

function assignedExpression(identifier) {
  let node = identifier;
  while (PATTERN_WRAPPERS.has(node.parent?.type)) node = node.parent;
  if (node.parent?.type === "AssignmentExpression" && node.parent.left === node)
    return node.parent.right;
  return node.parent?.type === "VariableDeclarator" ? node.parent.init : null;
}

function keyOf(property) {
  return property.computed ? literalString(property.key) : propertyName(property.key);
}

function preservesSelfDefault(pattern, context) {
  if (pattern?.type !== "AssignmentPattern" || pattern.left?.type !== "Identifier") return false;
  const fallback = unwrapExpression(pattern.right);
  if (fallback?.type !== "Identifier") return false;
  const variable = resolveVariable(pattern.left, context);
  if (!variable || resolveVariable(fallback, context) !== variable) return false;
  const property = pattern.parent;
  const object = property?.parent;
  if (property?.type !== "Property" || object?.type !== "ObjectPattern") return false;
  if (object.properties[0] !== property) return false;
  const assignment = object.parent;
  if (assignment?.type !== "AssignmentExpression" || assignment.left !== object) return false;
  const source = unwrapExpression(assignment.right);
  if (source?.type !== "ObjectExpression") return false;
  const key = keyOf(property);
  if (key === null) return false;
  const prototype = source.properties.find(
    (entry) => entry.type === "Property" && !entry.computed && keyOf(entry) === "__proto__",
  );
  const prototypeValue = unwrapExpression(prototype?.value);
  if (prototypeValue?.type !== "Literal" || prototypeValue.value !== null) return false;
  return source.properties.every((entry) => {
    if (
      entry.type !== "Property" ||
      entry.kind !== "init" ||
      unwrapExpression(entry.value)?.type !== "Literal"
    )
      return false;
    const sourceKey = keyOf(entry);
    return (
      sourceKey !== null && sourceKey !== key && (sourceKey !== "__proto__" || entry === prototype)
    );
  });
}

module.exports = { assignedExpression, preservesSelfDefault };
