"use strict";

const { unwrapExpression } = require("./async-ast");

function propertyName(node) {
  const current = unwrapExpression(node);
  if (!current) return null;
  if (current.type === "Literal") return String(current.value);
  if (typeof current.name === "string") return current.name;
  return literalString(current);
}

function memberPropertyName(node) {
  const current = unwrapExpression(node);
  if (current?.type !== "MemberExpression") return null;
  const property = unwrapExpression(current.property);
  if (current.computed && property?.type === "Identifier") return null;
  return propertyName(property);
}

function literalString(node) {
  const current = unwrapExpression(node);
  if (!current) return null;
  if (current.type === "Literal" && typeof current.value === "string") return current.value;
  if (current.type === "TemplateLiteral" && current.expressions.length === 0) {
    return current.quasis.map((quasi) => quasi.value.cooked ?? quasi.value.raw).join("");
  }
  return null;
}

function patternExport(pattern, name) {
  for (const property of pattern?.properties ?? []) {
    if (property.type !== "Property") continue;
    let value = property.value;
    while (value?.type === "AssignmentPattern") value = value.left;
    if (value?.type === "ObjectPattern") {
      // A nested pattern is a silent limit, not the inner export name.
      if (patternExport(value, name) !== undefined) return undefined;
      continue;
    }
    if (value?.type !== "Identifier" || value.name !== name) continue;
    if (!property.computed && property.key?.type === "Identifier") return property.key.name;
    return literalString(property.key);
  }
  return undefined;
}

function hasTopLevelRestBinding(pattern, name) {
  return (
    pattern?.type === "ObjectPattern" &&
    pattern.properties.some(
      (property) =>
        property.type === "RestElement" &&
        property.argument.type === "Identifier" &&
        property.argument.name === name,
    )
  );
}

function staticComputedPropertyName(node) {
  return literalString(unwrapExpression(node));
}

function stringMemberPropertyName(node) {
  if (!node.computed) return propertyName(node.property);
  return staticComputedPropertyName(node.property);
}

module.exports = {
  hasTopLevelRestBinding,
  literalString,
  memberPropertyName,
  patternExport,
  propertyName,
  staticComputedPropertyName,
  stringMemberPropertyName,
};
