"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { shouldCheckOptionsFile } = require("./required-call-selector-compile");
const { compileReporters, schema } = require("./no-fixed-string-catch-report-schema");
const {
  catchUsesError,
  collectCatchCalls,
  hasOnlyFixedStringArgs,
} = require("./no-fixed-string-catch-report-analysis");
const { createAliasIndex, resolveReportedCall } = require("./no-fixed-string-catch-report-match");

module.exports = rule(
  {
    type: "problem",
    docs: {
      description:
        "disallow catch clauses that call a configured reporter with only fixed strings without using the caught error",
      recommended: false,
    },
    schema,
    messages: {
      fixedStringCatchReport:
        "This catch block calls '{{reporter}}' with only fixed strings and never uses the caught error. Pass, log, inspect, or rethrow the error instead.",
      fixedStringReporterArguments:
        "'{{reporter}}' gets only fixed strings in this catch block. Pass the caught error or its message to this call.",
      customMessage: "{{message}}",
    },
  },
  (context) => {
    const options = context.options?.[0] || {};
    if (!shouldCheckOptionsFile(context.filename, options)) return {};
    const reporters = compileReporters(options.reporters);
    if (reporters.length === 0) return {};
    const suppressed = ruleSuppression(context, "no-fixed-string-catch-report");
    const strict = options.checkReporterArguments === true;
    const fallback = typeof options.message === "string" ? options.message : "";
    const aliases = createAliasIndex(context);
    const reported = new WeakMap();

    function emit(callNode, catchClause, reporter) {
      if (suppressed(callNode) || suppressed(catchClause)) return;
      let seen = reported.get(callNode);
      if (seen?.has(reporter.display)) return;
      if (!seen) {
        seen = new Set();
        reported.set(callNode, seen);
      }
      seen.add(reporter.display);
      const custom = reporter.message || fallback;
      if (custom) {
        context.report({ node: callNode, messageId: "customMessage", data: { message: custom } });
        return;
      }
      context.report({
        node: callNode,
        messageId: strict ? "fixedStringReporterArguments" : "fixedStringCatchReport",
        data: { reporter: reporter.display },
      });
    }

    return {
      Program(node) {
        aliases.record(node);
      },
      CatchClause(catchClause) {
        if (!strict && catchUsesError(catchClause, context.sourceCode)) return;
        for (const callNode of collectCatchCalls(catchClause, context.sourceCode)) {
          const hit = resolveReportedCall(callNode, reporters, context, aliases);
          if (!hit || !hasOnlyFixedStringArgs(hit.args, context.sourceCode)) continue;
          for (const reporter of hit.matches) emit(callNode, catchClause, reporter);
        }
      },
    };
  },
);
