"use strict";

const { mayContainAnyName, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { heldClientEnv } = require("./postgres-held-client-env");
const { straightHits } = require("./postgres-held-client-straight");

const RULE_ID = "postgres-no-external-call-while-holding-client";
const stringArray = { type: "array", items: { type: "string" } };
const transactionFactoriesSchema = {
  type: "array",
  items: {
    type: "object",
    additionalProperties: false,
    required: ["module", "export"],
    properties: {
      module: { type: "string", minLength: 1 },
      export: { type: "string", minLength: 1 },
      endMethods: { type: "array", items: { type: "string", minLength: 1 } },
      rollbackOnDispose: { type: "boolean" },
      clientProperty: { type: "string", minLength: 1 },
      poolArgument: { type: "integer", minimum: 0 },
    },
  },
};
const transactionEndHelpersSchema = {
  type: "array",
  items: {
    type: "object",
    additionalProperties: false,
    required: ["module", "export"],
    properties: {
      module: { type: "string", minLength: 1 },
      export: { type: "string", minLength: 1 },
      transactionArgument: { type: "integer", minimum: 0 },
    },
  },
};

// A hit needs both an awaited call and a hold. Keep escaped identifiers,
// computed strings and implicit default imports on the full analysis path.
function mayHoldClient(context, env) {
  const text = context.sourceCode?.text;
  if (typeof text !== "string") return true;
  if (!text.includes("await")) return false;
  if (
    env.transactionFactories.some((entry) => entry.export === "default" || entry.export === "*")
  ) {
    return true;
  }
  return mayContainAnyName(context, [
    "connect",
    ...env.checkoutHelpers,
    ...env.transactionHelpers,
    ...env.transactionFactories.map((entry) => entry.export),
  ]);
}

function mayCallExternal(context, env) {
  return mayContainAnyName(context, ["fetch", ...env.externalModules]);
}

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
          checkoutHelpers: stringArray,
          extraModules: stringArray,
          externalModules: stringArray,
          poolFactories: stringArray,
          transactionEndHelpers: transactionEndHelpersSchema,
          transactionFactories: transactionFactoriesSchema,
          transactionHelpers: stringArray,
        },
      },
    ],
    messages: {
      externalCall:
        "This awaited call to {{name}} keeps {{client}} checked out. Release the client before the call. A slow call outside Postgres pins a pooled connection until it finishes.",
    },
  },
  (context) => {
    const env = heldClientEnv(context.options?.[0] ?? {}, { external: true });
    if (!mayHoldClient(context, env) || !mayCallExternal(context, env)) return {};
    const suppressed = ruleSuppression(context, RULE_ID);
    return {
      "Program:exit"(node) {
        for (const hit of straightHits(node, env, true, context)) {
          if (suppressed(hit.node)) continue;
          context.report({
            node: hit.node,
            messageId: "externalCall",
            data: { client: hit.client || "client", name: hit.name || "call" },
          });
        }
      },
    };
  },
);
