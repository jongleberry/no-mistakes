"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { findContainingFunction, isFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { argumentAt } = require("./logical-call");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const {
  bindArgument,
  fixtureBindings,
  navigationMemberName,
  valueOf,
} = require("./playwright-navigation-bindings");

const RULE_ID = "playwright-no-voided-locator";
const LOCATOR_CREATORS = new Set([
  "locator",
  "frameLocator",
  "getByAltText",
  "getByLabel",
  "getByPlaceholder",
  "getByRole",
  "getByTestId",
  "getByText",
  "getByTitle",
]);
const LOCATOR_CHAINS = new Set([
  "filter",
  "first",
  "last",
  "nth",
  "and",
  "or",
  "contentFrame",
  "owner",
  "describe",
]);

function parameterValue(param, argument, context, bindings, parameters, active, aliases) {
  const omitted =
    argument === undefined ||
    (argument !== null && isDefinitelyUndefinedValue(argument, context.sourceCode));
  if (omitted && param?.type === "AssignmentPattern") {
    return locatorValue(param.right, context, parameters, active, new Set(aliases));
  }
  if (argument == null) return null;
  if (unwrapExpression(argument)?.type === "ObjectExpression") {
    const objectValue = valueOf(argument, context, parameters);
    if (objectValue?.kind === "fixtures") return objectValue;
  }
  return locatorValue(argument, context, bindings, active, new Set(aliases));
}

function assignedAfterBinding(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function returnedExpression(fn) {
  if (fn.body.type !== "BlockStatement") return fn.body;
  const statements = fn.body.body;
  const last = statements.at(-1);
  if (
    last?.type === "ReturnStatement" &&
    statements
      .slice(0, -1)
      .every((node) => node.type === "VariableDeclaration" && node.kind === "const")
  ) {
    return last.argument;
  }
  return null;
}

function locatorValue(node, context, bindings, active = new Set(), aliases = new Set()) {
  node = unwrapExpression(node);
  if (node?.type === "ConditionalExpression") {
    const consequent = locatorValue(node.consequent, context, bindings, active, new Set(aliases));
    const alternate = locatorValue(node.alternate, context, bindings, active, new Set(aliases));
    return consequent?.kind === "locator" || alternate?.kind === "locator"
      ? { kind: "locator" }
      : null;
  }
  if (node?.type === "Identifier") {
    const variable = resolveVariable(node, context);
    const bound = variable && !assignedAfterBinding(variable) ? bindings.get(variable) : undefined;
    if (bound) return bound;
    const init = unwrapExpression(stableConstInitializer(node, context, aliases));
    if (init?.type === "AwaitExpression") return valueOf(node, context, bindings);
    return locatorValue(init, context, bindings, active, aliases);
  }
  if (node?.type !== "CallExpression" && node?.type !== "MemberExpression") return null;
  const callee = node.type === "CallExpression" ? unwrapExpression(node.callee) : node;
  if (callee.type === "MemberExpression") {
    const receiver = locatorValue(callee.object, context, bindings, active, aliases);
    const member = navigationMemberName(callee, context);
    if (node.type === "MemberExpression") {
      return receiver?.kind === "fixtures" ? receiver.fixtures.get(member) : null;
    }
    if (
      (receiver?.kind === "page" && LOCATOR_CREATORS.has(member)) ||
      (receiver?.kind === "locator" && (LOCATOR_CREATORS.has(member) || LOCATOR_CHAINS.has(member)))
    ) {
      return { kind: "locator" };
    }
    return null;
  }
  const fn = isFunction(callee) ? callee : localFunction(callee, context);
  if (!fn || fn.async || fn.generator || active.has(fn)) return null;
  active.add(fn);
  try {
    const returned = returnedExpression(fn);
    if (!returned) return null;
    const parameters = new Map(bindings);
    for (const [index, param] of fn.params.entries()) {
      const argument = argumentAt(node.arguments, index);
      const value = parameterValue(param, argument, context, bindings, parameters, active, aliases);
      bindArgument(param, value, parameters, context);
    }
    return locatorValue(returned, context, parameters, active);
  } finally {
    active.delete(fn);
  }
}

module.exports = rule(
  {
    type: "problem",
    docs: { description: "disallow voided or discarded Playwright locators", recommended: false },
    schema: [],
    messages: {
      discarded: "Use this Playwright locator in an assertion or action, or remove it.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    if (suppressed.file) return {};
    const { extractCallTarget } = createBrowserBindings(context, new Set(["@playwright/test"]), {
      navigation: true,
    });
    const fixtures = new Map();
    const candidates = [];

    return {
      CallExpression(node) {
        const target = extractCallTarget(node);
        if (target?.kind === "fn") fixtures.set(target.fn, fixtureBindings(target.fn, context));
      },
      ExpressionStatement(node) {
        candidates.push([node, node.expression]);
      },
      "UnaryExpression[operator='void']"(node) {
        candidates.push([node, node.argument]);
      },
      "Program:exit"() {
        for (const [site, expression] of candidates) {
          if (suppressed(site)) continue;
          const bindings = new Map();
          for (let fn = findContainingFunction(site); fn; fn = findContainingFunction(fn)) {
            for (const [variable, value] of fixtures.get(fn) ?? []) bindings.set(variable, value);
          }
          if (locatorValue(expression, context, bindings)?.kind === "locator") {
            context.report({ node: site, messageId: "discarded" });
          }
        }
      },
    };
  },
);
