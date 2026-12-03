"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { stableVariable } = require("./async-target-bindings");
const { MAX_DEPTH } = require("./openai-chat-path");

function arrayContainer(node, context, seen = new Set(), variables = [], depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node) || depth >= MAX_DEPTH) return null;
  if (node.type === "ArrayExpression") return { array: node, variables };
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

function arraySlot(array, index) {
  for (const [offset, element] of array.elements.entries()) {
    // The spread can shift this and every later index.
    if (element?.type === "SpreadElement") return undefined;
    if (offset === index) return element;
  }
  return null;
}

module.exports = { arrayContainer, arrayIndex, arraySlot };
