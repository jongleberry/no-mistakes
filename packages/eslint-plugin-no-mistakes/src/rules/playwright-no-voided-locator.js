"use strict";

const { registrationModules, registrationSchema } = require("./playwright-registration");
const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { findContainingFunction } = require("./async-ast");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { fixtureBindings } = require("./playwright-navigation-bindings");
const { locatorValue } = require("./playwright-no-voided-locator-value");

const RULE_ID = "playwright-no-voided-locator";

module.exports = rule(
  {
    type: "problem",
    docs: { description: "disallow voided or discarded Playwright locators", recommended: false },
    schema: registrationSchema(),
    messages: {
      discarded: "Use this Playwright locator in an assertion or action, or remove it.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    if (suppressed.file) return {};
    const { extractCallTarget } = createBrowserBindings(context, registrationModules(context), {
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
