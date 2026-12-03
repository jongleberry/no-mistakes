"use strict";

const { unwrapExpression } = require("./async-ast");

function unconditionalChainReceiver(node) {
  let receiver = null;
  for (let current = node.expression; current;) {
    if (current.type !== "MemberExpression" && current.type !== "CallExpression") break;
    const operand = current.type === "MemberExpression" ? current.object : current.callee;
    if (current.optional) receiver = operand;
    current = unwrapExpression(operand);
  }
  return receiver;
}

function shortCircuitOperator(node) {
  if (node?.type === "LogicalExpression") return node.operator;
  if (node?.type === "AssignmentExpression" && ["&&=", "||=", "??="].includes(node.operator)) {
    return node.operator.slice(0, -1);
  }
  return null;
}

function eagerOperands(node) {
  switch (node?.type) {
    case "AssignmentExpression":
    case "BinaryExpression":
      return [node.left, node.right];
    case "UnaryExpression":
      return [node.argument];
    case "ArrayExpression":
      return node.elements;
    case "SequenceExpression":
    case "TemplateLiteral":
      return node.expressions;
    default:
      return null;
  }
}

module.exports = { eagerOperands, shortCircuitOperator, unconditionalChainReceiver };
