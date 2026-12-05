"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { heldClientEnv } = require("./postgres-held-client-env");
const { analyzeHeldClients } = require("./postgres-held-client-flow");
const { judgePoolCall } = require("./postgres-held-client-pool");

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
      unknownPoolCheckout:
        "Cannot tell whether this call checks out the same pool that issued {{client}}, which is still held. Pass {{client}} into the query. A second checkout from the same pool deadlocks when the pool is full.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const env = heldClientEnv(context.options?.[0] ?? {});
    return {
      Program(node) {
        const hits = new Map();
        analyzeHeldClients(node, context, env, (call, held) => {
          judgePoolCall(call, held, context, env, (site, hit) => {
            if (suppressed(site)) return;
            const prev = hits.get(site);
            if (!prev || (prev.certainty !== "definite" && hit.certainty === "definite")) {
              hits.set(site, hit);
            }
          });
        });
        for (const [site, hit] of hits) {
          context.report({
            node: site,
            messageId: hit.certainty === "definite" ? "poolCheckout" : "unknownPoolCheckout",
            data: { client: hit.client || "client" },
          });
        }
      },
    };
  },
);
