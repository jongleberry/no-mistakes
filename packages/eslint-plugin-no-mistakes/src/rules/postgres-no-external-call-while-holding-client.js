"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { parentMap } = require("./postgres-held-client-await");
const { heldClientEnv } = require("./postgres-held-client-env");
const { judgeExternalCall } = require("./postgres-held-client-external");
const { analyzeHeldClients } = require("./postgres-held-client-flow");

const RULE_ID = "postgres-no-external-call-while-holding-client";
const stringArray = { type: "array", items: { type: "string" } };

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "disallow an awaited call outside Postgres while a pooled client is still held",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          allowModules: stringArray,
          allowReceivers: stringArray,
          extraModules: stringArray,
          externalModules: stringArray,
          poolFactories: stringArray,
          transactionHelpers: stringArray,
        },
      },
    ],
    messages: {
      externalCall:
        "This awaited call to {{name}} keeps {{client}} checked out. Release the client before the call. A slow call outside Postgres pins a pooled connection until it finishes.",
      unknownExternalCall:
        "Cannot tell whether this awaited call to {{name}} leaves Postgres while {{client}} is still held. Release the client first. A slow call outside Postgres pins a pooled connection until it finishes.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const env = heldClientEnv(context.options?.[0] ?? {}, { external: true });
    const reported = new Set();
    return {
      Program(node) {
        const parents = parentMap(node, context.sourceCode);
        analyzeHeldClients(node, context, env, (call, held) => {
          judgeExternalCall(call, held, context, env, parents, (site, hit) => {
            const key = `${hit.certainty}:${site.range?.[0]}`;
            if (reported.has(key) || suppressed(site)) return;
            reported.add(key);
            context.report({
              node: site,
              messageId: hit.certainty === "definite" ? "externalCall" : "unknownExternalCall",
              data: { client: hit.client || "client", name: hit.name || "call" },
            });
          });
        });
      },
    };
  },
);
