"use strict";

const { literalString } = require("./ast-property-name");

// Each scope contains the static locator steps leading to its iframe.
// The last scope targets elements inside that frame, so it is not compared.
function locatorStep(method, args) {
  if (!args.length && method === "first") return 0;
  if (!args.length && method === "last") return -1;
  if (args.length !== 1) return null;
  const [arg] = args;
  if (method === "nth") {
    const negative = arg.type === "UnaryExpression" && arg.operator === "-";
    const value = negative ? arg.argument.value : arg.value;
    if (!Number.isInteger(value)) return null;
    return negative ? -value : value;
  }
  const text = literalString(arg);
  return text === null ? null : JSON.stringify([method, text]);
}

function mergeFramePaths(left, right) {
  if (left.length !== right.length) return null;
  // Keep the known constraints from either operand for the next composition.
  // A dynamic step can still belong to a frame of known depth.
  for (let i = 0; i < left.length - 1; i++) {
    if (left[i].length !== right[i].length) return null;
    for (let j = 0; j < left[i].length; j++) {
      left[i][j] ??= right[i][j];
      if (right[i][j] !== null && left[i][j] !== right[i][j]) return null;
    }
  }
  return "locator";
}

module.exports = { mergeFramePaths, locatorStep };
