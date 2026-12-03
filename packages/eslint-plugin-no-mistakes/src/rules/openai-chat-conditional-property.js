"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { defaultPresence } = require("./openai-chat-default-presence");
const { merge, other, SDK, unknown, UNKNOWN } = require("./openai-chat-path");

function conditionalProperty(node, name, tools, { literalContainer, lookup }) {
  const condition = unwrapSequence(unwrapExpression(node));
  if (condition?.type !== "ConditionalExpression") return null;
  const { context, modules, combine } = tools;
  const select = (branch) => {
    if (branch == null) return branch;
    const object = literalContainer(branch, context, new Set());
    return object?.object ? lookup(object, name, context) : undefined;
  };
  const left = select(condition.consequent);
  const right = select(condition.alternate);
  if (left === null && right === null) return null;
  if (left === undefined && right === undefined) {
    const leftObject = literalContainer(condition.consequent, context, new Set())?.object;
    const rightObject = literalContainer(condition.alternate, context, new Set())?.object;
    if (!leftObject || !rightObject) return null;
    return { ...unknown(), segments: [name], source: "unresolved", presence: "uncertain" };
  }
  const originOf = (value) =>
    value === null ? other() : value === undefined ? unknown() : combine(value, context, modules);
  const leftOrigin = originOf(left);
  const rightOrigin = originOf(right);
  const origin = merge(leftOrigin, rightOrigin);
  if (origin.status === UNKNOWN) {
    const sdkBranch = [leftOrigin, rightOrigin].find((branch) => branch.status === SDK);
    if (sdkBranch) origin.segments = sdkBranch.segments;
  }
  const leftPresence = left === null ? "missing" : defaultPresence(left, context);
  const rightPresence = right === null ? "missing" : defaultPresence(right, context);
  const leftObject = left && literalContainer(left, context, new Set())?.object;
  const rightObject = right && literalContainer(right, context, new Set())?.object;
  const nestedSources =
    literalContainer(condition.consequent, context, new Set())?.object &&
    literalContainer(condition.alternate, context, new Set())?.object &&
    (leftObject || rightObject) &&
    (leftObject || left == null) &&
    (rightObject || right == null);
  const nestedSource = (value) =>
    value ?? {
      type: "ObjectExpression",
      properties: value === null ? [] : [{ type: "SpreadElement" }],
    };
  return {
    ...origin,
    presence: leftPresence === rightPresence ? leftPresence : "uncertain",
    source: nestedSources
      ? {
          type: "ConditionalExpression",
          consequent: nestedSource(left),
          alternate: nestedSource(right),
        }
      : origin.status === UNKNOWN
        ? "unresolved"
        : null,
  };
}

module.exports = { conditionalProperty };
