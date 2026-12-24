"use strict";

const { rule } = require("../helpers");
const { unwrapTransparentParent } = require("./async-ast");
const { ruleSuppression } = require("../rule-suppression");
const helpers = require("./postgres-runtime-helpers");
const { fanoutMapCalls, mappedCall } = require("./postgres-fanout-calls");
const { limiterCheck } = require("./postgres-fanout-limiters");
const { mappedParameterCalls } = require("./postgres-fanout-parameters");
const { containsConcurrentTransactionQueries } = require("./postgres-transaction-fanout");
const { reportUnanalyzable, unanalyzablePolicy } = require("./postgres-unanalyzable");
const { changedBefore, storedBatchLists } = require("./stored-batch");

const {
  callbackContainsExecutor,
  executorBindings,
  executorOptionDefaults,
  executorOptionSchema,
  isPromiseAllCallee,
  isStaticallyBounded,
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
        unanalyzableLimiter:
          "Could not resolve whether the call that receives this query limits how many run at once. If it does not, await each query in order or pass the queries through a limiter.",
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
      // Each `Promise.all(tasks)`, with the batches declared above it that it waits for.
      const storedBatches = new Map();
      const mayLimit = limiterCheck(context, options);
      const reportLimiter = (node) => {
        // The default stays silent: a limiter is the usual way to follow this rule.
        if (configured.unanalyzable === "report")
          context.report({ node, messageId: "unanalyzableLimiter" });
      };

      const rememberStoredBatch = (node) => {
        const mapped = mappedCall(node, context);
        if (!mapped) return;
        const batch = unwrapTransparentParent(node);
        for (const list of storedBatchLists(context, batch)) {
          const wait = list.parent;
          if (
            wait.type === "CallExpression" &&
            wait.arguments[0] === list &&
            isPromiseAllCallee(wait.callee) &&
            !changedBefore(context, batch, wait)
          )
            storedBatches.set(wait, [...(storedBatches.get(wait) ?? []), mapped]);
        }
      };

      const checkParameterCalls = (mapped) => {
        for (const { call, argument, collection, unresolved } of mappedParameterCalls(
          mapped,
          context,
        )) {
          if (parameterCalls.get(call) === true || suppressed(call)) continue;
          if (isStaticallyBounded(collection, options.chunkFunctionNames, context)) continue;
          const hit = unresolved
            ? "unresolved-helper"
            : callbackContainsExecutor(argument, bindings, context, true, mayLimit);
          if (hit && !(hit === "limited" && parameterCalls.has(call)))
            parameterCalls.set(call, hit);
        }
      };

      return {
        Program(node) {
          bindings = executorBindings(node, options, context.filename, context);
        },
        "Program:exit"() {
          for (const [call, status] of parameterCalls) {
            if (status === true) {
              context.report({ node: call, messageId: "unboundedFanout" });
            } else if (status === "limited") {
              reportLimiter(call);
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
          rememberStoredBatch(node);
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
          const batches = [
            ...fanoutMapCalls(node, isPromiseAllCallee, context),
            ...(storedBatches.get(node) ?? []),
          ]
            .filter(
              ({ source }) => !isStaticallyBounded(source, options.chunkFunctionNames, context),
            )
            .map((mapped) => ({
              mapped,
              hit: callbackContainsExecutor(mapped.callback, bindings, context, false, mayLimit),
            }));
          const hits = new Set(batches.map(({ hit }) => hit));
          if (hits.has(true)) {
            context.report({ node, messageId: "unboundedFanout" });
            return;
          }
          if (hits.has("unresolved")) {
            reportUnanalyzable(context, node, unanalyzablePolicy(configured));
          } else if (hits.has("limited")) {
            reportLimiter(node);
          }
          for (const { mapped, hit } of batches) {
            if (hit !== "unresolved") checkParameterCalls(mapped);
          }
        },
      };
    },
  ),
  { __test: helpers },
);
