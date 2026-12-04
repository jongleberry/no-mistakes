"use strict";

const { unwrapExpression } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");
const { patternKey } = require("./playwright-static-call-alias");

function trialOnly(node, context) {
  return (node.arguments ?? []).some(
    (argument) =>
      argument && argument.type !== "SpreadElement" && trialTrue(argument, context, new Set()),
  );
}

function trialTrue(node, context, seen) {
  node = unwrapExpression(node);
  if (node?.type === "ObjectExpression") {
    return node.properties.some((property) => {
      if (property?.type === "SpreadElement") return trialTrue(property.argument, context, seen);
      if (
        property?.type !== "Property" ||
        property.computed ||
        property.kind !== "init" ||
        property.method
      ) {
        return false;
      }
      return patternKey(property) === "trial" && staticTrue(property.value, context, new Set());
    });
  }
  if (node?.type !== "Identifier" || seen.has(node)) return false;
  seen.add(node);
  const init = stableConstInitializer(node, context, new Set());
  return Boolean(init && trialTrue(init, context, seen));
}

function staticTrue(node, context, seen) {
  node = unwrapExpression(node);
  if (node?.type === "Literal") return node.value === true;
  if (node?.type !== "Identifier" || seen.has(node)) return false;
  seen.add(node);
  const init = stableConstInitializer(node, context, new Set());
  return Boolean(init && staticTrue(init, context, seen));
}

module.exports = { trialOnly };
