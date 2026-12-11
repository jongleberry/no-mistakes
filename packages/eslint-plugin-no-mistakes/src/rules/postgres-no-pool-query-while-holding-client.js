"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { heldClientEnv } = require("./postgres-held-client-env");
const { straightHits } = require("./postgres-held-client-straight");

const RULE_ID = "postgres-no-pool-query-while-holding-client";

module.exports = rule(
  {
    type: "problem",
    docs: {
      description:
        "disallow a second checkout from a pool while a client from that pool is still held",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          checkoutHelpers: { type: "array", items: { type: "string" } },
          extraModules: { type: "array", items: { type: "string" } },
          poolFactories: { type: "array", items: { type: "string" } },
          transactionHelpers: { type: "array", items: { type: "string" } },
        },
      },
    ],
    messages: {
      poolCheckout:
        "This call checks out another connection from the same pool while {{client}} is still held. Run the query on {{client}} instead. A full pool deadlocks when every holder waits for a second connection.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const env = heldClientEnv(context.options?.[0] ?? {});
    return {
      "Program:exit"(node) {
        for (const hit of straightHits(node, env, false, context)) {
          if (suppressed(hit.node)) continue;
          context.report({
            node: hit.node,
            messageId: "poolCheckout",
            data: { client: hit.client || "client" },
          });
        }
      },
    };
  },
);
