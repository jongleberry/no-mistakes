"use strict";

const { resolveVariable } = require("./postgres-query-text");

const EQUALITY = new Set(["==", "===", "!=", "!=="]);
const NONCOERCING_UNARY = new Set(["!", "typeof", "void"]);

function nullish(node, context) {
  return (
    (node.type === "Literal" && node.raw === "null") ||
    (node.type === "Identifier" &&
      node.name === "undefined" &&
      !resolveVariable(node, context)?.defs.length)
  );
}

function nullishComparison(value, context) {
  const parent = value.parent;
  if (parent.type !== "BinaryExpression" || !EQUALITY.has(parent.operator)) return false;
  const other = parent.left === value ? parent.right : parent.left;
  return nullish(other, context);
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
  const parent = identifier.parent;
  const negated = parent.type === "UnaryExpression" && parent.operator === "!";
  return (
    (negated || nullishComparison(identifier, context)) &&
    outerLogicalTest(parent).parent.type === "IfStatement"
  );
}

function dateRead(value, context) {
  const parent = value.parent;
  if (parent.type === "BinaryExpression")
    return (
      parent.operator === "===" || parent.operator === "!==" || nullishComparison(value, context)
    );
  const test = outerLogicalTest(value);
  const consumer = test.parent;
  return (
    consumer.test === test ||
    (consumer.type === "UnaryExpression" && NONCOERCING_UNARY.has(consumer.operator))
  );
}

module.exports = { nullishGuardRead, dateRead };
