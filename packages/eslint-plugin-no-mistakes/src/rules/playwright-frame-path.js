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
  // A selector chain has no one-to-one mapping to locator calls.
  if (text === null || (method === "locator" && text.includes(">>"))) return null;
  return JSON.stringify([method, text]);
}

function mergeScope(shorter, longer) {
  const aligned = shorter.length === longer.length;
  for (let j = 0; j < shorter.length; j++) {
    // One opaque selector can encode several steps. The remaining steps
    // may no longer line up, so keep the expanded path.
    if (!aligned && shorter[j] === null) return longer;
    longer[j] ??= shorter[j];
    if (shorter[j] !== null && shorter[j] !== longer[j]) return null;
  }
  return aligned ? longer : null;
}

function mergeFramePaths(left, right) {
  if (left.length !== right.length) return null;
  for (let i = 0; i < left.length - 1; i++) {
    const a = left[i];
    const b = right[i];
    const merged = a.length < b.length ? mergeScope(a, b) : mergeScope(b, a);
    if (!merged) return null;
    left[i] = merged;
  }
  return "locator";
}

module.exports = { mergeFramePaths, locatorStep };
