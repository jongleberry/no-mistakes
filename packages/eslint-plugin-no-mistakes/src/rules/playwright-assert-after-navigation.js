"use strict";

const { registrationSchema } = require("./playwright-registration");
const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { directTestFlow } = require("./playwright-direct-test-flow");

const RULE_ID = "playwright-assert-after-navigation";

module.exports = rule(
  {
    type: "problem",
    docs: { description: "require a web-first assertion after navigation", recommended: false },
    schema: registrationSchema(),
    messages: {
      missingAssertion:
        "Add an awaited web-first assertion on the destination before the next navigation or the end of the test.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    return {
      CallExpression(node) {
        const flow = directTestFlow(node, context);
        for (const navigation of flow?.unchecked ?? []) {
          if (!suppressed(navigation))
            context.report({ node: navigation, messageId: "missingAssertion" });
        }
      },
    };
  },
);
