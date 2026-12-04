"use strict";

const { argumentAt } = require("./logical-call");
const { bindArgument, valueOf } = require("./playwright-navigation-bindings");

function helperArguments(target, node, context, bindings) {
  const args = new Map(bindings);
  for (const [index, param] of target.params.entries()) {
    const argument = argumentAt(node.arguments, index);
    const supplied = valueOf(argument, context, bindings);
    const value =
      param.type === "AssignmentPattern" &&
      (argument === undefined || supplied?.kind === "undefined")
        ? valueOf(param.right, context, args)
        : supplied;
    bindArgument(param, value, args, context);
  }
  return args;
}

module.exports = { helperArguments };
