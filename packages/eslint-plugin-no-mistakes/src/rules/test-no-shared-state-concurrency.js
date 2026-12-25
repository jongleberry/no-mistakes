"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const {
  isReassigned,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { memberPropertyName } = require("./logical-call");
const { propertyName } = require("./test-no-shared-state-callees");

// `it.concurrent(...)` and `it.sequential(...)`, also through a const alias or a table call.
function calleeConcurrency(callee, context, seen = new Set()) {
  const current = unwrapExpression(callee);
  if (current?.type === "SequenceExpression")
    return calleeConcurrency(current.expressions.at(-1), context, seen);
  if (current?.type === "CallExpression") return calleeConcurrency(current.callee, context, seen);
  if (current?.type === "MemberExpression") {
    const name = memberPropertyName(current);
    if (name === "concurrent") return true;
    return name === "sequential" ? false : calleeConcurrency(current.object, context, seen);
  }
  const variable = current?.type === "Identifier" ? resolveVariable(current, context) : null;
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable" || seen.has(variable) || isReassigned(current, context)) return null;
  return calleeConcurrency(def.node.init, context, seen.add(variable));
}

// The value itself, or what a `const` of this file holds.
function writtenValue(node, context) {
  const value = unwrapExpression(node);
  return unwrapExpression(stableConstInitializer(value, context, new Set())) ?? value;
}

// What this file cannot read counts as concurrent, and only a literal `true` as sequential.
// `read` holds the result of each object, so one that spreads itself is read once.
function optionConcurrency(node, context, read = new Map()) {
  const options = writtenValue(node, context);
  if (options.type === "Literal" || isFunction(options) || localFunction(options, context))
    return null;
  if (options.type !== "ObjectExpression") return true;
  if (read.has(options)) return read.get(options);
  read.set(options, true);
  let concurrency = null;
  for (const property of options.properties) {
    if (property.type === "SpreadElement") {
      concurrency = optionConcurrency(property.argument, context, read) ?? concurrency;
      continue;
    }
    const name = property.computed ? null : propertyName(property.key);
    const { value } = property.value;
    if (name === null || name === "concurrent") concurrency = value !== false;
    if (name === "sequential" && value === true) concurrency = false;
  }
  read.set(options, concurrency);
  return concurrency;
}

// Is this an object, or a variable of this file declared with one?
function startsAsObject(node, context) {
  const value = unwrapExpression(node);
  if (value.type !== "Identifier") return value.type === "ObjectExpression";
  const declared = resolveVariable(value, context)?.defs[0]?.node;
  return (
    declared?.id?.type === "Identifier" &&
    unwrapExpression(declared.init)?.type === "ObjectExpression"
  );
}

// Does this test or suite call run its tests at the same time? Null when it does not say.
function callConcurrency(node, context) {
  // Options stand between the name and the callback. A last argument that this file cannot read
  // is the callback or a timeout.
  const args = node.arguments.slice(1);
  const stated = args
    .filter((argument, index) => index < args.length - 1 || startsAsObject(argument, context))
    .map((argument) => optionConcurrency(argument, context));
  return stated.find((value) => value !== null) ?? calleeConcurrency(node.callee, context);
}

module.exports = { callConcurrency };
