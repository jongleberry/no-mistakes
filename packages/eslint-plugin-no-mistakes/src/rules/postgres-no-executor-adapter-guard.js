"use strict";

const { resolveVariable } = require("./postgres-query-text");

const EQUALITY = new Set(["==", "===", "!=", "!=="]);

function nullish(node, context) {
  return (
    (node.type === "Literal" && node.raw === "null") ||
    (node.type === "Identifier" &&
      node.name === "undefined" &&
      !resolveVariable(node, context)?.defs.length)
  );
}

function guardTest(value, context) {
  const parent = value.parent;
  if (parent.type === "UnaryExpression") return parent.operator === "!" ? parent : null;
  if (parent.type !== "BinaryExpression" || !EQUALITY.has(parent.operator)) return null;
  const other = parent.left === value ? parent.right : parent.left;
  return nullish(other, context) ? parent : null;
}

function outerLogicalTest(test) {
  while (test.parent.type === "LogicalExpression" && test.parent.operator !== "??") {
    test = test.parent;
  }
  return test;
}

// `if (!row)` / `if (row == null)`, alone or as an operand of `||` / `&&`, only
// reads the binding. Whether the consequent exits is left to the checker: the
// projection type stays nullable unless every path that reaches it narrowed it.
function nullishGuardRead(identifier, context) {
  const guard = guardTest(identifier, context);
  return guard !== null && outerLogicalTest(guard).parent.type === "IfStatement";
}

function booleanRead(value, context) {
  const parent = value.parent;
  if (
    parent.type === "BinaryExpression" &&
    (parent.operator === "===" || parent.operator === "!==")
  )
    return true;
  const test = outerLogicalTest(guardTest(value, context) ?? value);
  return test.parent.test === test;
}

module.exports = { nullishGuardRead, booleanRead };
