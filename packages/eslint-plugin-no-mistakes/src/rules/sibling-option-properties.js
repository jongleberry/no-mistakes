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
  if (variable) {
    if (variable.defs.length !== 1 || hasLaterWrite(variable)) return false;
    const def = variable.defs[0];
    if (def.type === "Parameter") return true;
    if (def.type !== "Variable" || def.node.id.type !== "Identifier") return false;
    // Ambient declarations represent external inputs. An ordinary declaration
    // without an initializer has no value to assume, even in comparisons.
    if (def.parent?.declare) return true;
    const init = unwrapExpression(def.node.init);
    return init?.type === "CallExpression" || init?.type === "MemberExpression";
  }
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

// Logical operators return operands. Only ?? replaces nullish values while
// preserving other falsy values. Keep null distinct from undefined because
// only undefined is exempt as a forbidden option.
const UNDEFINED = 1;
const NULL_VALUE = 8;
const NULLISH = UNDEFINED | NULL_VALUE;
const FALSY = 2;
const TRUTHY = 4;
const UNKNOWN = NULLISH | FALSY | TRUTHY;
const fallbackMask = { "&&": TRUTHY, "||": NULLISH | FALSY, "??": NULLISH };

function guardTruth(expression, sourceCode) {
  const possible = guardValues(expression, sourceCode, new Map());
  if (possible === TRUTHY) return true;
  return possible & TRUTHY ? null : false;
}

function isUnsetOption(expression, sourceCode) {
  return (
    isDefinitelyUndefinedValue(expression, sourceCode) ||
    guardValues(expression, sourceCode, new Map()) === UNDEFINED
  );
}

function guardValues(expression, sourceCode, values) {
  const node = unwrapExpression(expression);
  const evaluate = (child) => guardValues(child, sourceCode, values);
  switch (node.type) {
    case "Identifier": {
      const init = constantInitializer(node, sourceCode);
      if (init) {
        // Only active recursion sees the provisional unknown. Sibling
        // operands reuse completed results even in a shared alias graph.
        if (values.has(init)) return values.get(init);
        values.set(init, UNKNOWN);
        const result = evaluate(init);
        values.set(init, result);
        return result;
      }
      const variable = findVariable(sourceCode, node);
      const def = variable?.defs[0];
      if (
        variable?.defs.length === 1 &&
        def.type === "Variable" &&
        !def.node.init &&
        !def.parent?.declare &&
        !variable.references.some((ref) => ref.isWrite())
      )
        return UNDEFINED;
      if (!variable?.defs.length) {
        if (node.name === "undefined") return UNDEFINED;
        if (node.name === "NaN") return FALSY;
        if (node.name === "Infinity") return TRUTHY;
      }
      return UNKNOWN;
    }
    case "Literal":
      if (node.regex) return TRUTHY;
      if (node.value == null) return NULL_VALUE;
      return node.value ? TRUTHY : FALSY;
    case "ArrayExpression":
    case "ObjectExpression":
    case "ClassExpression":
    case "FunctionExpression":
    case "ArrowFunctionExpression":
    case "NewExpression":
      return TRUTHY;
    case "UnaryExpression":
      if (node.operator === "void") return UNDEFINED;
      if (node.operator === "typeof") return TRUTHY;
      if (node.operator === "!") {
        const inner = evaluate(node.argument);
        return (inner & TRUTHY ? FALSY : 0) | (inner & (NULLISH | FALSY) ? TRUTHY : 0);
      }
      break;
    case "LogicalExpression": {
      const left = evaluate(node.left);
      const fallback = fallbackMask[node.operator];
      return (left & ~fallback) | (left & fallback ? evaluate(node.right) : 0);
    }
    case "ConditionalExpression": {
      const test = evaluate(node.test);
      return (
        (test & TRUTHY ? evaluate(node.consequent) : 0) |
        (test & (NULLISH | FALSY) ? evaluate(node.alternate) : 0)
      );
    }
    case "BinaryExpression": {
      if (!["===", "!=="].includes(node.operator)) return UNKNOWN;
      const left = resolveStaticLiteral(node.left, sourceCode);
      const right = resolveStaticLiteral(node.right, sourceCode);
      if (!left.known || !right.known) return TRUTHY | FALSY;
      return (left.value === right.value) === (node.operator === "===") ? TRUTHY : FALSY;
    }
  }
  const literal = resolveStaticLiteral(node, sourceCode);
  if (!literal.known) return UNKNOWN;
  return literal.value ? TRUTHY : FALSY;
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
  isUnsetOption,
  resolveStaticLiteral,
  staticKey,
};
