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
    const init = constantInitializer(current, sourceCode);
    if (init && !seen.has(init)) {
      seen.add(init);
      return resolveStaticLiteral(init, sourceCode, seen);
    }
  }
  return { known: false };
}

function constantInitializer(identifier, sourceCode) {
  const variable = findVariable(sourceCode, identifier);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    def.node?.id?.type !== "Identifier" ||
    !def.node.init ||
    hasLaterWrite(variable)
  )
    return null;
  return def.node.init;
}

// Guard truthiness is broader than the JSON literals allowed for whenValue.
function guardTruth(expression, sourceCode, values = new Map()) {
  const node = unwrapExpression(expression);
  switch (node.type) {
    case "Identifier": {
      const init = constantInitializer(node, sourceCode);
      if (init) {
        // Only an active recursion sees the provisional unknown. Sibling
        // operands reuse the completed value, even in a shared alias graph.
        if (values.has(init)) return values.get(init);
        values.set(init, null);
        const truth = guardTruth(init, sourceCode, values);
        values.set(init, truth);
        return truth;
      }
      if (["undefined", "NaN"].includes(node.name) && !findVariable(sourceCode, node)?.defs.length)
        return false;
      return null;
    }
    case "Literal":
      return Boolean(node.regex || node.value);
    case "ArrayExpression":
    case "ObjectExpression":
    case "ClassExpression":
    case "FunctionExpression":
    case "ArrowFunctionExpression":
    case "NewExpression":
      return true;
    case "UnaryExpression":
      if (node.operator === "void") return false;
      if (node.operator === "typeof") return true;
      if (node.operator === "!") {
        const value = guardTruth(node.argument, sourceCode, values);
        return value === null ? null : !value;
      }
      break;
    case "LogicalExpression": {
      const left = guardTruth(node.left, sourceCode, values);
      const right = guardTruth(node.right, sourceCode, values);
      if (node.operator === "&&") return left === false || right === false ? false : left && right;
      if (node.operator === "||")
        return left || right || (left === false && right === false ? false : null);
      return left === right ? left : null;
    }
    case "BinaryExpression": {
      if (!["===", "!=="].includes(node.operator)) return null;
      const left = resolveStaticLiteral(node.left, sourceCode);
      const right = resolveStaticLiteral(node.right, sourceCode);
      return left.known && right.known
        ? (left.value === right.value) === (node.operator === "===")
        : null;
    }
  }
  const literal = resolveStaticLiteral(node, sourceCode);
  return literal.known ? Boolean(literal.value) : null;
}

function isForbiddenPropertyPresent(property, sourceCode) {
  if (!property) return false;
  if (property.kind !== "init") return true;
  return !isDefinitelyUndefinedValue(property.value, sourceCode);
}

module.exports = {
  guardTruth,
  hasStableReads,
  isForbiddenPropertyPresent,
  resolveStaticLiteral,
  staticKey,
};
