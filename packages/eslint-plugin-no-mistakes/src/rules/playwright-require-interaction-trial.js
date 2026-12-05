"use strict";

const { unwrapExpression } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");
const { patternKey, staticString } = require("./playwright-static-call-alias");

function trialOnly(node, context) {
  return (node.arguments ?? []).some(
    (argument) =>
      argument &&
      argument.type !== "SpreadElement" &&
      trialValue(argument, context, new Set()) === true,
  );
}

function trialValue(node, context, seen) {
  node = unwrapExpression(node);
  if (node?.type === "ObjectExpression") return objectTrial(node, context, seen);
  if (node?.type !== "Identifier") return undefined;
  const init = stableConstInitializer(node, context, seen);
  return init ? trialValue(init, context, seen) : undefined;
}

function objectTrial(node, context, seen) {
  let trial = null;
  let known = true;
  for (const property of node.properties) {
    if (property?.type === "SpreadElement") {
      const spread = trialValue(property.argument, context, new Set(seen));
      if (spread === true || spread === false) {
        trial = spread;
        known = true;
      } else if (spread !== null) {
        trial = null;
        known = false;
      }
      continue;
    }
    const key = propertyKey(property, context);
    if (key === null || (key === "trial" && (property.kind !== "init" || property.method))) {
      trial = null;
      known = false;
      continue;
    }
    if (key !== "trial") continue;
    const value = staticBool(property.value, context, new Set());
    if (value === undefined) {
      trial = null;
      known = false;
      continue;
    }
    trial = value;
    known = true;
  }
  return known ? trial : undefined;
}

function propertyKey(property, context) {
  if (property?.type !== "Property") return null;
  return property.computed ? staticString(property.key, context) : patternKey(property);
}

function staticBool(node, context, seen) {
  node = unwrapExpression(node);
  if (node?.type === "Literal") {
    if (node.value === true || node.value === false) return node.value;
    return undefined;
  }
  if (node?.type !== "Identifier") return undefined;
  const init = stableConstInitializer(node, context, seen);
  return init ? staticBool(init, context, seen) : undefined;
}

module.exports = { trialOnly };
