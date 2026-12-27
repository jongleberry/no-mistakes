"use strict";

const { unwrapExpression } = require("./async-ast");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { literalString, propertyName } = require("./module-mock-helpers");

function staticKey(property) {
  if (property.type !== "Property") return null;
  if (property.computed) return literalString(unwrapExpression(property.key));
  return propertyName(property.key);
}

function findVariable(sourceCode, identifier) {
  if (!sourceCode?.getScope) return null;
  let scope = sourceCode.getScope(identifier);
  while (scope) {
    const variable = scope.variables.find((candidate) => candidate.name === identifier.name);
    if (variable) return variable;
    scope = scope.upper;
  }
  return null;
}

function hasLaterWrite(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function hasStableReads(identifier, sourceCode) {
  const variable = findVariable(sourceCode, identifier);
  if (variable) return !hasLaterWrite(variable);
  // Undeclared globals have no binding. Their reads and writes propagate to
  // the outermost scope as unresolved references.
  let scope = sourceCode.getScope(identifier);
  while (scope.upper) scope = scope.upper;
  return !scope.through.some((ref) => ref.identifier.name === identifier.name && ref.isWrite());
}

function resolveStaticLiteral(node, sourceCode, seen = new Set()) {
  const current = unwrapExpression(node);
  if (!current) return { known: false };
  if (current.type === "Literal") {
    if (current.regex || typeof current.value === "bigint") return { known: false };
    return { known: true, value: current.value };
  }
  if (current.type === "TemplateLiteral" && current.expressions.length === 0) {
    const cooked = current.quasis[0]?.value?.cooked;
    return cooked == null ? { known: false } : { known: true, value: cooked };
  }
  if (
    current.type === "UnaryExpression" &&
    (current.operator === "+" || current.operator === "-")
  ) {
    const inner = unwrapExpression(current.argument);
    if (inner?.type === "Literal" && typeof inner.value === "number") {
      return { known: true, value: current.operator === "-" ? -inner.value : +inner.value };
    }
    return { known: false };
  }
  if (current.type === "Identifier") {
    const variable = findVariable(sourceCode, current);
    if (!variable || seen.has(variable) || variable.defs.length !== 1) return { known: false };
    const def = variable.defs[0];
    if (
      def.type !== "Variable" ||
      def.parent?.kind !== "const" ||
      def.node?.id?.type !== "Identifier" ||
      !def.node.init ||
      hasLaterWrite(variable)
    ) {
      return { known: false };
    }
    seen.add(variable);
    return resolveStaticLiteral(def.node.init, sourceCode, seen);
  }
  return { known: false };
}

function isForbiddenPropertyPresent(property, sourceCode) {
  if (!property) return false;
  if (property.kind !== "init") return true;
  return !isDefinitelyUndefinedValue(property.value, sourceCode);
}

module.exports = { hasStableReads, isForbiddenPropertyPresent, resolveStaticLiteral, staticKey };
