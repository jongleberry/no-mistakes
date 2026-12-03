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

module.exports = { unconditionalChainReceiver };
