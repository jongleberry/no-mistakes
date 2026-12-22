"use strict";

const { unwrapExpression } = require("./async-ast");
const { constSegment } = require("./forbidden-member-chains-match");
const { literalString, propertyName } = require("./module-mock-helpers");

const SKIP_CALL_DESCEND = new Set([
  "CatchClause",
  "FunctionDeclaration",
  "FunctionExpression",
  "ArrowFunctionExpression",
]);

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

function isStableConst(variable) {
  if (!variable || variable.defs.length !== 1) return false;
  const def = variable.defs[0];
  return (
    def.type === "Variable" &&
    def.parent?.kind === "const" &&
    def.node?.id?.type === "Identifier" &&
    !hasLaterWrite(variable)
  );
}

function isFixedString(node, sourceCode, seen = new Set()) {
  const current = unwrapExpression(node);
  if (!current) return false;
  if (current.type === "Literal") return typeof current.value === "string";
  if (current.type === "TemplateLiteral") {
    return current.expressions.every((expr) => isFixedString(expr, sourceCode, seen));
  }
  if (current.type === "BinaryExpression" && current.operator === "+") {
    return (
      isFixedString(current.left, sourceCode, seen) &&
      isFixedString(current.right, sourceCode, seen)
    );
  }
  if (current.type === "Identifier") {
    const variable = findVariable(sourceCode, current);
    if (!isStableConst(variable) || seen.has(variable)) return false;
    const init = variable.defs[0].node.init;
    if (!init) return false;
    seen.add(variable);
    const fixed = isFixedString(init, sourceCode, seen);
    seen.delete(variable);
    return fixed;
  }
  return false;
}

function hasOnlyFixedStringArgs(args, sourceCode) {
  if (!Array.isArray(args) || args.length === 0) return false;
  return args.every((arg) => arg?.type !== "SpreadElement" && isFixedString(arg, sourceCode));
}

function isTypeOnlyReference(ref) {
  if (ref.isValueReference === false) return true;
  let current = ref.identifier.parent;
  while (current?.type === "TSQualifiedName") current = current.parent;
  return current?.type === "TSTypeQuery";
}

function catchUsesError(catchClause, sourceCode) {
  if (!catchClause.param) return false;
  const variables = sourceCode.getDeclaredVariables(catchClause);
  if (variables.length === 0) return false;
  const [bodyStart, bodyEnd] = catchClause.body.range;
  for (const variable of variables) {
    for (const ref of variable.references) {
      if (isTypeOnlyReference(ref) || !ref.isRead()) continue;
      const [refStart, refEnd] = ref.identifier.range;
      if (refStart >= bodyStart && refEnd <= bodyEnd) return true;
    }
  }
  return false;
}

function collectCatchCalls(catchClause, sourceCode) {
  const calls = [];
  function walk(node) {
    if (!node?.type || SKIP_CALL_DESCEND.has(node.type)) return;
    if (node.type === "CallExpression") calls.push(node);
    for (const key of sourceCode.visitorKeys[node.type] || []) {
      const value = node[key];
      if (Array.isArray(value)) {
        for (const child of value) walk(child);
      } else {
        walk(value);
      }
    }
  }
  for (const statement of catchClause.body.body) walk(statement);
  return calls;
}

function staticKey(property) {
  if (property.type !== "Property") return null;
  if (property.computed) return literalString(unwrapExpression(property.key));
  return propertyName(property.key);
}

function memberKey(member, context) {
  if (!member.computed) return propertyName(member.property);
  const literal = literalString(unwrapExpression(member.property));
  if (literal !== null) return literal;
  const resolved = constSegment(member.property, context);
  return typeof resolved === "string" ? resolved : null;
}

module.exports = {
  catchUsesError,
  collectCatchCalls,
  findVariable,
  hasLaterWrite,
  hasOnlyFixedStringArgs,
  memberKey,
  staticKey,
};
