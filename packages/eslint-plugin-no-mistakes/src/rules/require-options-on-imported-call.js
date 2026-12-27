"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { rule } = require("../helpers");
const { createTargetMatcher } = require("./async-targets");
const {
  compileImportedCallTargets,
  hasRequiredOptions,
  importedCallOptionsSchema,
  isDefinitelyUndefinedValue,
  matchingTargets,
  staticPropertyName,
  visiblePropertyNames,
} = require("./imported-call-options");
const { compileForbiddenSiblingOptions } = require("./imported-call-sibling-conflicts");
const { reportMissing, reportSiblingConflicts } = require("./imported-call-report");
const { shouldCheckOptionsFile } = require("./required-call-selector-compile");
const { createCallSelectors } = require("./required-call-selectors");

module.exports = Object.assign(
  rule(
    {
      type: "problem",
      docs: {
        description:
          "require a statically visible options object on configured imported, global, or receiver-shaped calls",
        recommended: false,
      },
      schema: importedCallOptionsSchema,
      messages: {
        missingOptions:
          "Call '{{calleeName}}' from '{{source}}' must pass a statically visible options object at argument {{optionsPosition}} containing {{propertyMatch}} of: {{requiredProperties}}.",
        customOptions: "{{message}}",
        tooManyArguments: "Call '{{calleeName}}' must pass at most {{maxArguments}} arguments.",
        invalidOptionValue:
          "Call '{{calleeName}}' passes option(s) {{properties}} with a value that is not an allowed factory call.",
        forbiddenObjectOption:
          "Option '{{optionPath}}' cannot be set when '{{whenPath}}' is {{whenValue}}.",
        forbiddenSiblingOption:
          "Option '{{optionPath}}' cannot be set on '{{calleeName}}' when '{{whenPath}}' is {{whenValue}}.",
      },
    },
    (context) => {
      const options = context.options?.[0] || {};
      if (!shouldCheckOptionsFile(context.filename, options)) return {};
      const optionTargets = compileImportedCallTargets(options);
      const selectors = createCallSelectors(context, options);
      const forbiddenSiblingOptions = compileForbiddenSiblingOptions(
        options.forbiddenSiblingOptions,
      );
      const hasCalls = optionTargets.length > 0 || selectors.hasTargets;
      if (!hasCalls && !forbiddenSiblingOptions) return {};
      const matcher = optionTargets.length > 0 ? createTargetMatcher(context) : null;
      const suppressed = ruleSuppression(context, "require-options-on-imported-call");
      const fallback = typeof options.message === "string" ? options.message : "";
      const reported = new WeakMap();

      const visitors = {};
      if (forbiddenSiblingOptions) {
        const target = { forbiddenSiblingOptions, requiredProperties: [] };
        visitors.ObjectExpression = (node) => {
          if (!suppressed(node))
            reportSiblingConflicts(context, node, target, null, fallback, reported, node);
        };
      }
      if (!hasCalls) return visitors;
      return {
        ...visitors,
        ...(matcher ? matcher.visitors : {}),
        Program(node) {
          matcher?.visitors.Program(node);
          selectors.record(node);
        },
        CallExpression(node) {
          const resolved = matcher?.resolveCallTarget(node, true) || null;
          if (matcher && resolved) {
            for (const target of matchingTargets(
              optionTargets,
              resolved.source,
              resolved.calleeNames ?? resolved.calleeName,
            )) {
              reportMissing(
                context,
                node,
                target,
                resolved,
                suppressed,
                fallback,
                reported,
                resolved.arguments,
              );
            }
          }
          const report = (match) =>
            reportMissing(
              context,
              node,
              match.target,
              match.resolved,
              suppressed,
              fallback,
              reported,
              match.arguments,
            );
          for (const match of selectors.matches(node)) report(match);
          // A call another selector already reported is not reported again by spelling.
          if (!reported.has(node)) selectors.identifierMatches(node).forEach(report);
        },
      };
    },
  ),
  {
    __test: {
      compileImportedCallTargets,
      hasRequiredOptions,
      isDefinitelyUndefinedValue,
      staticPropertyName,
      visiblePropertyNames,
    },
  },
);
