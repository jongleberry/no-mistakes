"use strict";

const { unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./test-no-shared-state-aliases");
const { canonicalValue, immutableConstDef } = require("./test-no-unfailable-assertion-paths");

// Keep a known undefined distinct from an expression we cannot evaluate.
function primitive(node, context, allowUndefined = true) {
  const current = unwrapExpression(node);
  if (current.type === "Identifier") {
    if (
      allowUndefined &&
      current.name === "undefined" &&
      !resolveVariable(current, context)?.defs.length
    ) {
      return { literal: undefined };
    }
    const decl = immutableConstDef(current, context);
    return decl?.id.type === "Identifier" ? primitive(decl.init, context, allowUndefined) : null;
  }
  if (!["Literal", "TemplateLiteral", "UnaryExpression"].includes(current.type)) return null;
  const value = canonicalValue(current, context);
  return value && "literal" in value ? value : null;
}

function isConstPrimitiveLiteral(node, context, allowUndefined = true) {
  return primitive(node, context, allowUndefined) !== null;
}

const unary = new Map([
  ["toBeDefined", (value) => value !== undefined],
  ["toBeUndefined", (value) => value === undefined],
  ["toBeTruthy", Boolean],
  ["toBeFalsy", (value) => !value],
  ["toBeNull", (value) => value === null],
  ["toBeNaN", Number.isNaN],
]);

const comparisons = new Map([
  ["toBeGreaterThan", (a, b) => a > b],
  ["toBeGreaterThanOrEqual", (a, b) => a >= b],
  ["toBeLessThan", (a, b) => a < b],
  ["toBeLessThanOrEqual", (a, b) => a <= b],
]);

function numeric(value) {
  return typeof value === "number" || typeof value === "bigint";
}

function matches(matcher, actual, args) {
  if (unary.has(matcher) && args.length === 0) return unary.get(matcher)(actual);
  const [expected, digits = 2] = args;
  if (
    matcher === "toBeCloseTo" &&
    args.length <= 2 &&
    typeof actual === "number" &&
    typeof expected === "number" &&
    typeof digits === "number"
  ) {
    return actual === expected || Math.abs(actual - expected) < 0.5 * 10 ** -digits;
  }
  if (args.length !== 1) return null;
  if (["toBe", "toEqual", "toStrictEqual"].includes(matcher)) return Object.is(actual, expected);
  if (comparisons.has(matcher) && numeric(actual) && numeric(expected)) {
    return comparisons.get(matcher)(actual, expected);
  }
  if (matcher === "toBeTypeOf" && typeof expected === "string") return typeof actual === expected;
  if (typeof actual !== "string") return null;
  if (matcher === "toHaveLength" && Number.isSafeInteger(expected) && expected >= 0)
    return actual.length === expected;
  if (typeof expected !== "string") return null;
  if (matcher === "toMatch" || matcher === "toContain") return actual.includes(expected);
  if (matcher === "toContainEqual") return [...actual].includes(expected);
  return null;
}

function constantAssertionPasses({ actual, matcher, matcherArgs, negated }, context) {
  const value = primitive(actual, context);
  if (!value) return null;
  const args = [];
  for (const arg of matcherArgs) {
    if (arg.type === "SpreadElement") return null;
    const expected = primitive(arg, context);
    if (!expected) return null;
    args.push(expected.literal);
  }
  const result = matches(matcher, value.literal, args);
  return result !== null && result !== negated;
}

module.exports = { constantAssertionPasses, isConstPrimitiveLiteral };
