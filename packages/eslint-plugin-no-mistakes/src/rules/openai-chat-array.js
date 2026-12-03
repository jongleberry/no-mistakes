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

function literalArrayProof(node, context, depth, requireEveryChoice) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || depth > MAX_DEPTH) return false;
  if (node.type === "ArrayExpression") return true;
  if (depth >= MAX_DEPTH) return false;
  if (node.type === "AwaitExpression")
    return literalArrayProof(node.argument, context, depth + 1, requireEveryChoice);
  if (
    node.type === "ConditionalExpression" ||
    (node.type === "LogicalExpression" && node.operator === "??")
  ) {
    const choices = arrayOperands(node, context);
    const matches = (choice) => literalArrayProof(choice, context, depth + 1, requireEveryChoice);
    return requireEveryChoice ? choices.every(matches) : choices.some(matches);
  }
  if (node.type !== "Identifier") return false;
  const init = stableVariable(node, context)?.defs[0].node.init;
  return literalArrayProof(init, context, depth + 1, requireEveryChoice);
}

function isKnownLiteralArray(node, context, depth = 0) {
  return literalArrayProof(node, context, depth, true);
}

function arrayOperands(node, context) {
  if (node.type === "ConditionalExpression") return [node.consequent, node.alternate];
  return node.type === "LogicalExpression" && node.operator === "??"
    ? nullishOperands(node, context)
    : [node];
}

function collectAwaitedChoices(node, context, depth, variables, choices) {
  node = unwrapSequence(unwrapExpression(node));
  if (node && depth <= MAX_DEPTH) {
    if (node.type === "ArrayExpression") {
      choices.push({ node, depth, variables });
      return;
    }
    if (depth < MAX_DEPTH && node.type === "Identifier") {
      const variable = stableVariable(node, context);
      if (variable) {
        collectAwaitedChoices(
          variable.defs[0].node.init,
          context,
          depth + 1,
          variables.concat(variable),
          choices,
        );
        return;
      }
    }
    if (depth < MAX_DEPTH && node.type === "AssignmentExpression" && node.operator === "=") {
      collectAwaitedChoices(node.right, context, depth + 1, variables, choices);
      return;
    }
    if (depth < MAX_DEPTH && node.type === "AwaitExpression") {
      collectAwaitedChoices(node.argument, context, depth + 1, variables, choices);
      return;
    }
    if (
      depth < MAX_DEPTH &&
      (node.type === "ConditionalExpression" ||
        (node.type === "LogicalExpression" && node.operator === "??"))
    ) {
      for (const choice of arrayOperands(node, context)) {
        collectAwaitedChoices(choice, context, depth + 1, variables, choices);
      }
      return;
    }
  }
  choices.push({ node: null, depth, variables });
}

function awaitedChoices(node, context, depth) {
  const choices = [];
  collectAwaitedChoices(node.argument, context, depth + 1, [], choices);
  return choices;
}

function knownArrayAliasParent(node, context, depth) {
  const parent = node.parent;
  if (parent?.type === "AwaitExpression" && literalArrayProof(parent, context, depth, false))
    return parent;
  if (
    parent?.type === "ConditionalExpression" &&
    (parent.consequent === node || parent.alternate === node) &&
    literalArrayProof(node, context, depth + 1, false)
  ) {
    return parent;
  }
  if (parent?.type !== "LogicalExpression" || parent.operator !== "??") return null;
  const choices = nullishOperands(parent, context);
  return choices.includes(node) && literalArrayProof(node, context, depth, false) ? parent : null;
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
  knownArrayAliasParent,
};
