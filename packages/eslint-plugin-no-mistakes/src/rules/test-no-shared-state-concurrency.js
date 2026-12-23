"use strict";

const { unwrapExpression } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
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

// `it(name, { concurrent: true }, fn)`. A value this file cannot read counts as concurrent.
function optionConcurrency(args) {
  let concurrency = null;
  for (const argument of args.map(unwrapExpression)) {
    if (argument?.type !== "ObjectExpression") continue;
    for (const property of argument.properties) {
      const name = property.type === "Property" && !property.computed && propertyName(property.key);
      const off = property.value?.type === "Literal" && property.value.value === false;
      if (name === "concurrent") concurrency = !off;
      if (name === "sequential" && !off) concurrency = false;
    }
  }
  return concurrency;
}

// Does this test or suite call run its tests at the same time? Null when it does not say.
function callConcurrency(node, context) {
  return optionConcurrency(node.arguments) ?? calleeConcurrency(node.callee, context);
}

module.exports = { callConcurrency };
