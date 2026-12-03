"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { defaultPresence } = require("./openai-chat-default-presence");
const { literalContainer } = require("./openai-chat-object");
const { lookup } = require("./openai-chat-object-property");
const { merge, other, unknown } = require("./openai-chat-path");

function conditionalProperty(node, name, tools) {
  const condition = unwrapSequence(unwrapExpression(node));
  if (condition?.type !== "ConditionalExpression") return null;
  const { context, modules, combine } = tools;
  const select = (branch) => {
    if (branch === null || branch === "unresolved") return branch;
    const object = literalContainer(branch, context, new Set());
    if (object?.hitDepth) return "unresolved";
    if (!object) return undefined;
    const value = lookup(object, name, context);
    return value === undefined ? "unresolved" : value;
  };
  const left = select(condition.consequent);
  const right = select(condition.alternate);
  if (left === undefined || right === undefined) return null;
  const classify = (value) => {
    if (value === "unresolved") return unknown();
    return value ? combine(value, context, modules) : other();
  };
  const origin = merge(classify(left), classify(right));
  const leftPresence = defaultPresence(left, context);
  const rightPresence = defaultPresence(right, context);
  return {
    ...origin,
    presence: leftPresence === rightPresence ? leftPresence : "uncertain",
    source: { type: "ConditionalExpression", consequent: left, alternate: right },
  };
}

module.exports = { conditionalProperty };
