"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { call, directTestFlow, imported, member } = require("./playwright-direct-test-flow");

const RULE_ID = "playwright-require-interaction";

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "require a user action in Playwright tests that navigate",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          allowTags: { type: "array", items: { type: "string" }, uniqueItems: true },
        },
      },
    ],
    messages: {
      missingAction:
        "This test navigates with page.goto but does not perform a user action. Add a click, fill, or other user action, or tag the test to opt out.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const allow = new Set(context.options[0]?.allowTags ?? ["@smoke"]);
    return {
      CallExpression(node) {
        const flow = directTestFlow(node, context);
        if (!flow?.navigates || flow.acts || suppressed(node)) return;
        const suites = enclosingPlaywrightSuites(node, context);
        if (
          tagged(node, allow) ||
          suites.some((suite) => tagged(suite, allow)) ||
          hasApplicableSetup(suites, context)
        )
          return;
        context.report({ node, messageId: "missingAction" });
      },
    };
  },
);

function tagged(node, allow) {
  if (allow.size === 0) return false;
  const titleArgument = node.arguments[0];
  const title =
    titleArgument?.type === "TemplateLiteral" && titleArgument.expressions.length === 0
      ? titleArgument.quasis[0].value.cooked
      : titleArgument?.value;
  if (typeof title === "string" && title.split(/\s+/u).some((word) => allow.has(word))) return true;
  if (node.arguments.length !== 3) return false;
  const value = effectiveTag(node.arguments[1]);
  if (value === null) return true;
  const tags = value?.type === "ArrayExpression" ? value.elements : [value];
  return tags.some((tag) => tag?.type === "Literal" && allow.has(tag.value));
}

function effectiveTag(details) {
  if (details.type !== "ObjectExpression") return null;
  for (let index = details.properties.length - 1; index >= 0; index--) {
    const property = details.properties[index];
    if (property.type === "SpreadElement") {
      const value = effectiveTag(property.argument);
      if (value !== undefined) return value;
    } else {
      if (property.computed) return null;
      if ((property.key.name ?? property.key.value) === "tag") return property.value;
    }
  }
  return undefined;
}

function enclosingPlaywrightSuites(node, context) {
  const ancestors = context.sourceCode.getAncestors(node);
  return ancestors.filter((ancestor) => {
    const registration = call(ancestor);
    const callee = member(registration?.callee);
    if (!callee || !ancestors.includes(registration.arguments.at(-1))) return false;
    let describe = callee;
    while (describe && ["only", "serial", "parallel"].includes(describe.property.name)) {
      describe = member(describe.object);
    }
    return describe?.property.name === "describe" && imported(describe.object, "test", context);
  });
}

function hasApplicableSetup(suites, context) {
  const program = context.sourceCode.ast;
  const bodies = [program.body];
  for (const suite of suites) {
    let callback = suite.arguments.at(-1);
    while (["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion"].includes(callback.type)) {
      callback = callback.expression;
    }
    if (callback.body?.type !== "BlockStatement") return true;
    bodies.push(callback.body.body);
  }
  return bodies.some((body) =>
    body.some((statement) => {
      const registration = statement.type === "ExpressionStatement" && call(statement.expression);
      const callee = member(registration?.callee);
      return (
        callee &&
        ["beforeAll", "beforeEach"].includes(callee.property.name) &&
        imported(callee.object, "test", context)
      );
    }),
  );
}
