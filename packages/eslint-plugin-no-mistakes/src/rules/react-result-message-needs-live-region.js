"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { names, tag, prop, spread, literal, parents, mentions } = require("./react-feedback");

const results = new Set(["error", "success", "message"]);

function announced(node, alerts) {
  return alerts.has(tag(node)) || spread(node) || prop(node, "role") || prop(node, "aria-live");
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "Announce conditional result messages to screen readers",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          resultClasses: names,
          alertComponents: names,
        },
      },
    ],
    messages: {
      silent:
        'Screen readers may miss this result. Use role="alert" for errors or a persistent <output> or role="status" for success.',
    },
  },
  (context) => {
    const { resultClasses, alertComponents = [] } = context.options[0] ?? {};
    if (!resultClasses?.length) return {};
    const classes = new Set(resultClasses);
    const alerts = new Set(["output", ...alertComponents]);
    const suppressed = ruleSuppression(context, "react-result-message-needs-live-region");
    return {
      JSXElement(node) {
        if (
          !literal(node, "className")
            ?.split(/\s+/)
            .some((token) => classes.has(token)) ||
          announced(node, alerts)
        )
          return;
        let conditional = false;
        let named = false;
        for (const { element, condition } of parents(node, { result: true })) {
          if (element) {
            if (announced(element, alerts)) return;
          } else {
            conditional = true;
            named ||= mentions(condition, results);
          }
        }
        if (
          !conditional ||
          (!named && !node.children.some((child) => mentions(child.expression, results)))
        )
          return;
        if (!suppressed(node.openingElement))
          context.report({ node: node.openingElement, messageId: "silent" });
      },
    };
  },
);
