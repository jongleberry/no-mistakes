"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { parentMap } = require("./postgres-held-client-await");
const { heldClientEnv } = require("./postgres-held-client-env");
const { judgeExternalAwait, judgeExternalCall } = require("./postgres-held-client-external-judge");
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
    return {
      Program(node) {
        const parents = parentMap(node, context.sourceCode);
        const hits = new Map();
        const collect = (site, hit) => {
          if (suppressed(site)) return;
          const prev = hits.get(site);
          if (!prev || (prev.certainty !== "definite" && hit.certainty === "definite")) {
            hits.set(site, hit);
          }
        };
        env.onAwait = (awaitNode, held) => {
          judgeExternalAwait(awaitNode, held, context, env, parents, collect);
        };
        analyzeHeldClients(node, context, env, (call, held) => {
          judgeExternalCall(call, held, context, env, parents, collect);
        });
        for (const [site, hit] of hits) {
          context.report({
            node: site,
            messageId: hit.certainty === "definite" ? "externalCall" : "unknownExternalCall",
            data: { client: hit.client || "client", name: hit.name || "call" },
          });
        }
      },
    };
  },
);
