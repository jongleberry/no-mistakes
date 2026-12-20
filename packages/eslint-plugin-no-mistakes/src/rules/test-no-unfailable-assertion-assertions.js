"use strict";

const { options } = require("../helpers");
const { unwrapExpression } = require("./async-ast");
const { EXPECT_MODULES, isExpectCallee, memberName, unwrap } = require("./test-message-expect");
const { resolveVariable } = require("./test-no-shared-state-aliases");
const { moduleLoad } = require("./module-load");
const {
  canonicalPath,
  canonicalValue,
  immutableConstDef,
  samePath,
  sameValue,
} = require("./test-no-unfailable-assertion-paths");
const { moduleMember } = require("./test-no-wall-time-assertions-bindings");

const ASSERTION_MODULES = new Set([...EXPECT_MODULES, "@playwright/test"]);
const SAME_VALUE_MATCHERS = new Set(["toBe", "toEqual", "toStrictEqual"]);
const CONSTANT_VALUE_MATCHERS = new Set([
  "toBe",
  "toEqual",
  "toStrictEqual",
  "toBeDefined",
  "toBeUndefined",
  "toBeTruthy",
  "toBeFalsy",
  "toBeNull",
  "toBeNaN",
  "toBeGreaterThan",
  "toBeGreaterThanOrEqual",
  "toBeLessThan",
  "toBeLessThanOrEqual",
  "toBeCloseTo",
  "toContain",
  "toContainEqual",
  "toMatch",
  "toHaveLength",
  "toBeTypeOf",
  "toBeInstanceOf",
]);

// Configured `expectSources` extend the framework modules for this file only.
// Keyed by the options array so files linted under different overrides never share a set.
const moduleSets = new WeakMap();
function assertionModules(context) {
  const sources = options(context).expectSources;
  if (!sources?.length) return ASSERTION_MODULES;
  let modules = moduleSets.get(sources);
  if (!modules) {
    modules = new Set([...ASSERTION_MODULES, ...sources]);
    moduleSets.set(sources, modules);
  }
  return modules;
}

function isFrameworkExpect(node, context) {
  const modules = assertionModules(context);
  if (
    isExpectCallee(node, context, new Set(), modules, {
      allowForwarding: false,
      allowPoll: false,
    })
  ) {
    return true;
  }
  const member = moduleMember(unwrap(node), context);
  return member?.name === "expect" && modules.has(member.source);
}

function relativeExport(node, context) {
  const load = moduleLoad(node, context);
  return /^\.\.?[\\/]/.test(load?.source ?? "") ? load.exportName : null;
}

function unresolvedExpect(node, context) {
  const callee = unwrap(node);
  if (relativeExport(callee, context)) return true;
  if (callee?.type === "MemberExpression" && memberName(callee) === "soft")
    return unresolvedExpect(callee.object, context);
  if (callee?.type === "CallExpression") {
    const factory = unwrap(callee.callee);
    if (relativeExport(factory, context)) return true;
    if (factory?.type !== "MemberExpression") return false;
    return (
      Boolean(relativeExport(factory.object, context)) ||
      (memberName(factory) === "extend" &&
        (isFrameworkExpect(factory.object, context) || unresolvedExpect(factory.object, context)))
    );
  }
  if (callee?.type !== "Identifier") return false;
  const declaration = immutableConstDef(callee, context);
  return declaration?.id.type === "Identifier" && unresolvedExpect(declaration.init, context);
}

function parseAssertion(node, context, allowUnresolvedExpect = false) {
  const callee = unwrap(node.callee);
  const matcher = memberName(callee);
  if (!matcher || callee.property.type === "SequenceExpression") return null;
  let current = unwrap(callee.object);
  let negated = false;
  let asyncModifier = null;
  while (current?.type === "MemberExpression") {
    const modifier = memberName(current);
    if (current.property.type === "SequenceExpression") return null;
    if (modifier === "not") {
      negated = !negated;
    } else if (modifier === "resolves" || modifier === "rejects") {
      asyncModifier = modifier;
    } else {
      return null;
    }
    current = unwrap(current.object);
  }
  if (current?.type !== "CallExpression") return null;
  const knownExpect = isFrameworkExpect(current.callee, context);
  if (!knownExpect && !(allowUnresolvedExpect && unresolvedExpect(current.callee, context)))
    return null;
  const actual = current.arguments[0];
  if (!actual || actual.type === "SpreadElement") return null;
  if (current.arguments.slice(1).some((arg) => arg.type !== "Literal")) return null;
  return {
    expectCall: current,
    knownExpect,
    actual,
    matcher,
    negated,
    asyncModifier,
    matcherArgs: node.arguments,
  };
}

function isConstPrimitiveLiteral(node, context, allowUndefined = true) {
  const current = unwrapExpression(node);
  if (current.type === "Literal") return !current.regex;
  if (current.type === "TemplateLiteral") return current.expressions.length === 0;
  if (
    current.type === "UnaryExpression" &&
    (current.operator === "-" || current.operator === "+")
  ) {
    const arg = unwrapExpression(current.argument);
    return (
      arg.type === "Literal" && (typeof arg.value === "number" || typeof arg.value === "bigint")
    );
  }
  if (current.type !== "Identifier") return false;
  const variable = resolveVariable(current, context);
  if (!variable?.defs.length) return allowUndefined && current.name === "undefined";
  const decl = immutableConstDef(current, context);
  return Boolean(
    decl?.id.type === "Identifier" && isConstPrimitiveLiteral(decl.init, context, allowUndefined),
  );
}

// Only extend self-comparison when every possible branch is primitive.
// Comparing the binding as well as the operator keeps distinct constants distinct.
function repeatedPrimitive(left, right, context) {
  left = unwrapExpression(left);
  right = unwrapExpression(right);
  if (left.type !== right.type) return false;
  const pair = (key) => repeatedPrimitive(left[key], right[key], context);
  if (left.type === "ConditionalExpression")
    return pair("test") && pair("consequent") && pair("alternate");
  if (
    left.type === "LogicalExpression" ||
    (left.type === "BinaryExpression" && left.operator === "+")
  )
    return left.operator === right.operator && pair("left") && pair("right");
  return (
    isConstPrimitiveLiteral(left, context, false) &&
    isConstPrimitiveLiteral(right, context, false) &&
    sameValue(canonicalValue(left, context), canonicalValue(right, context))
  );
}

function isSameValueAssertion(assertion, context) {
  if (assertion.asyncModifier) return false;
  if (
    CONSTANT_VALUE_MATCHERS.has(assertion.matcher) &&
    isConstPrimitiveLiteral(assertion.actual, context)
  ) {
    return assertion.matcherArgs.every(
      (arg) => arg.type !== "SpreadElement" && isConstPrimitiveLiteral(arg, context),
    );
  }
  if (
    !assertion.negated &&
    SAME_VALUE_MATCHERS.has(assertion.matcher) &&
    assertion.matcherArgs.length === 1 &&
    assertion.matcherArgs[0].type !== "SpreadElement"
  ) {
    return (
      repeatedPrimitive(assertion.actual, assertion.matcherArgs[0], context) ||
      sameValue(
        canonicalValue(assertion.actual, context),
        canonicalValue(assertion.matcherArgs[0], context),
      )
    );
  }
  return false;
}

module.exports = {
  canonicalPath,
  immutableConstDef,
  isConstPrimitiveLiteral,
  isSameValueAssertion,
  parseAssertion,
  relativeExport,
  samePath,
};
