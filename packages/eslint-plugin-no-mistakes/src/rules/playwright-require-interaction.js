"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { directTestFlow, enclosingPlaywrightSuites } = require("./playwright-direct-test-flow");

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
        if (
          tagged(node, allow) ||
          enclosingPlaywrightSuites(node, context).some((suite) => tagged(suite, allow))
        )
          return;
        context.report({ node, messageId: "missingAction" });
      },
    };
  },
);

function tagged(node, allow) {
  const titleArgument = node.arguments[0];
  const title =
    titleArgument?.type === "TemplateLiteral" && titleArgument.expressions.length === 0
      ? titleArgument.quasis[0].value.cooked
      : titleArgument?.value;
  if (typeof title === "string" && title.split(/\s+/u).some((word) => allow.has(word))) return true;
  const details = node.arguments[1];
  if (details?.type !== "ObjectExpression") return false;
  return details.properties.some((property) => {
    if (
      property.type !== "Property" ||
      property.computed ||
      (property.key.name ?? property.key.value) !== "tag"
    )
      return false;
    const tags =
      property.value.type === "ArrayExpression" ? property.value.elements : [property.value];
    return tags.some((tag) => tag?.type === "Literal" && allow.has(tag.value));
  });
}
