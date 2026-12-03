"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { stableVariable } = require("./async-target-bindings");
const { nullishOperands } = require("./openai-chat-default-presence");
const { MAX_DEPTH } = require("./openai-chat-path");
const firstSpreadByArray = new WeakMap();

function arrayContainer(node, context, seen = new Set(), variables = [], depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node) || depth > MAX_DEPTH) return null;
  if (node.type === "ArrayExpression") return { array: node, variables };
  if (depth >= MAX_DEPTH) return null;
  if (node.type === "AwaitExpression") {
    return arrayContainer(node.argument, context, seen, variables, depth + 1);
  }
  if (node.type !== "Identifier") return null;
  const variable = stableVariable(node, context);
  if (!variable) return null;
  return arrayContainer(
    variable.defs[0].node.init,
    context,
    new Set(seen).add(node),
    variables.concat(variable),
    depth + 1,
  );
}

function arrayIndex(name) {
  const index = Number(name);
  return Number.isInteger(index) && index >= 0 && index < 0xffffffff && String(index) === name;
}

function isKnownLiteralArray(node, context, depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || depth > MAX_DEPTH) return false;
  if (node.type === "ArrayExpression") return true;
  if (depth >= MAX_DEPTH) return false;
  if (node.type === "AwaitExpression")
    return isKnownLiteralArray(node.argument, context, depth + 1);
  if (node.type === "ConditionalExpression") {
    return (
      isKnownLiteralArray(node.consequent, context, depth + 1) &&
      isKnownLiteralArray(node.alternate, context, depth + 1)
    );
  }
  if (node.type === "LogicalExpression" && node.operator === "??") {
    return nullishOperands(node, context).every((choice) =>
      isKnownLiteralArray(choice, context, depth + 1),
    );
  }
  if (node.type !== "Identifier") return false;
  const init = stableVariable(node, context)?.defs[0].node.init;
  return isKnownLiteralArray(init, context, depth + 1);
}

function arrayOperands(node, context) {
  if (node.type === "ConditionalExpression") return [node.consequent, node.alternate];
  return node.type === "LogicalExpression" && node.operator === "??"
    ? nullishOperands(node, context)
    : [node];
}

function awaitedChoices(node, context, depth) {
  return arrayOperands(unwrapSequence(unwrapExpression(node.argument)), context).map((choice) =>
    isKnownLiteralArray(choice, context, depth + 1) ? choice : null,
  );
}

function arraySlot(array, index) {
  let firstSpread = firstSpreadByArray.get(array);
  if (firstSpread === undefined) {
    firstSpread = array.elements.findIndex((element) => element?.type === "SpreadElement");
    firstSpreadByArray.set(array, firstSpread);
  }
  if (firstSpread >= 0 && index >= firstSpread) return undefined;
  return array.elements[index] ?? null;
}

module.exports = {
  arrayContainer,
  arrayIndex,
  arrayOperands,
  arraySlot,
  awaitedChoices,
  isKnownLiteralArray,
};
