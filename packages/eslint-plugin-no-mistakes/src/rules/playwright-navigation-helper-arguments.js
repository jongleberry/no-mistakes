"use strict";

const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { argumentAt } = require("./logical-call");
const { bindArgument, valueOf } = require("./playwright-navigation-bindings");

function helperArguments(target, node, context, bindings) {
  const args = new Map(bindings);
  for (const [index, param] of target.params.entries()) {
    const argument = argumentAt(node.arguments, index);
    const value =
      param.type === "AssignmentPattern" &&
      (argument === undefined || isDefinitelyUndefinedValue(argument, context.sourceCode))
        ? valueOf(param.right, context, args)
        : valueOf(argument, context, bindings);
    bindArgument(param, value, args, context);
  }
  return args;
}

module.exports = { helperArguments };
