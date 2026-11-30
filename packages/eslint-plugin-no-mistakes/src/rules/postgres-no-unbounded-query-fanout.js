"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const helpers = require("./postgres-runtime-helpers");
const { fanoutMapCall } = require("./postgres-fanout-calls");
const { mappedParameterCalls } = require("./postgres-fanout-parameters");
const { containsConcurrentTransactionQueries } = require("./postgres-transaction-fanout");
const { reportUnanalyzable, unanalyzablePolicy } = require("./postgres-unanalyzable");

const {
  callbackContainsExecutor,
  executorBindings,
  executorOptionDefaults,
  executorOptionSchema,
  isPromiseAllCallee,
  isStaticallyBounded,
  mapCallArgument,
} = helpers;

module.exports = Object.assign(
  rule(
    {
      type: "problem",
      docs: {
        description: "disallow unbounded Promise.all map fan-out of query executors",
        recommended: false,
      },
      schema: [
        executorOptionSchema({
          transactionCallbackNames: { type: "array", items: { type: "string" } },
          chunkFunctionNames: { type: "array", items: { type: "string" } },
        }),
      ],
      messages: {
        unanalyzable:
          "This mapped query executor is not a static import, require, or import-equals binding. Write the module specifier as a string literal so the fan-out can be judged. A dynamic module is not a clean result.",
        unanalyzableHelperCall:
          "This helper's mapped callback cannot be traced. Call an immutable helper with explicit arguments or literal array spreads so the fan-out can be checked.",
        unanalyzableTransactionWrapper:
          "The transaction wrapper cannot be verified. Use an immutable import or require from the configured executor module so the parallel queries can be checked.",
        concurrentTransactionQueries:
          "These queries share one transaction executor. Await each query in order or combine them into one statement.",
        unboundedFanout:
          "Do not fan out unbounded mapped executor calls through Promise.all(). Use a static array, a SCREAMING_CASE constant, or a configured chunk helper first.",
      },
    },
    (context) => {
      const configured = context.options?.[0] ?? {};
      const options = executorOptionDefaults(configured);
      options.transactionCallbackNames = configured.transactionCallbackNames ?? [];
      const suppressed = ruleSuppression(context, "postgres-no-unbounded-query-fanout");
      let bindings = new Set();
      const parameterCalls = new Map();

      return {
        Program(node) {
          bindings = executorBindings(node, options, context.filename, context);
        },
        "Program:exit"() {
          for (const [call, status] of parameterCalls) {
            if (status === true) {
              context.report({ node: call, messageId: "unboundedFanout" });
            } else {
              reportUnanalyzable(
                context,
                call,
                unanalyzablePolicy(context.options?.[0]),
                status === "unresolved-helper" ? "unanalyzableHelperCall" : "unanalyzable",
              );
            }
          }
        },
        CallExpression(node) {
          if (suppressed(node)) return;
          const transaction = containsConcurrentTransactionQueries(node, context, options);
          if (transaction === "unresolved") {
            reportUnanalyzable(
              context,
              node,
              unanalyzablePolicy(configured),
              "unanalyzableTransactionWrapper",
            );
            return;
          }
          if (transaction === true) {
            context.report({ node, messageId: "concurrentTransactionQueries" });
            return;
          }
          // Preserve direct-call recall while adding stricter static forwarding.
          const mapped =
            (isPromiseAllCallee(node.callee) && mapCallArgument(node)) ||
            fanoutMapCall(node, isPromiseAllCallee, context);
          if (!mapped) return;
          if (isStaticallyBounded(mapped.source, options.chunkFunctionNames, context)) return;
          const hit = callbackContainsExecutor(mapped.callback, bindings, context);
          if (hit === "unresolved") {
            reportUnanalyzable(context, node, unanalyzablePolicy(context.options?.[0]));
            return;
          }
          if (hit === true) {
            context.report({ node, messageId: "unboundedFanout" });
            return;
          }
          for (const { call, argument, collection, unresolved } of mappedParameterCalls(
            mapped,
            context,
          )) {
            if (parameterCalls.get(call) === true || suppressed(call)) continue;
            if (isStaticallyBounded(collection, options.chunkFunctionNames, context)) continue;
            const argumentHit = unresolved
              ? "unresolved-helper"
              : callbackContainsExecutor(argument, bindings, context, true);
            if (argumentHit) parameterCalls.set(call, argumentHit);
          }
        },
      };
    },
  ),
  { __test: helpers },
);
