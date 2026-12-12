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

function compareFrames(left, right) {
  if (left.length !== right.length) return null;
  let uncertain = false;
  for (let i = 0; i < left.length - 1; i++) {
    if (left[i].length !== right[i].length) return null;
    for (let j = 0; j < left[i].length; j++) {
      if (left[i][j] === null || right[i][j] === null) uncertain = true;
      else if (left[i][j] !== right[i][j]) return null;
    }
  }
  return uncertain ? "unknown" : "locator";
}

module.exports = { compareFrames, locatorStep };
