"use strict";

const { argumentAt } = require("./logical-call");
const { hasRequiredOptions } = require("./imported-call-options");
const { exceedsMaxArguments, invalidValueProperties } = require("./imported-call-values");
const { findSiblingOptionConflicts } = require("./imported-call-sibling-conflicts");

// Same call and same requirement share one finding. A different property set,
// match mode, argument position, or message is a separate finding.
function requirementKey(target, fallback) {
  return JSON.stringify([
    target.optionsPosition,
    target.propertyMatch,
    [...target.requiredProperties].sort(),
    target.message || fallback || "",
    target.maxArguments ?? null,
    target.allowedValueCallees ?? null,
    target.allowShorthand ?? null,
  ]);
}

function rememberKey(reported, node, key) {
  const seen = reported.get(node);
  if (seen?.has(key)) return false;
  if (seen) seen.add(key);
  else reported.set(node, new Set([key]));
  return true;
}

function siblingConflictKey(target, conflict, customMessage) {
  return JSON.stringify([
    "sibling",
    target.optionsPosition,
    conflict.entry.objectPath,
    conflict.entry.whenProperty,
    conflict.entry.whenValue,
    conflict.entry.forbidProperty,
    customMessage || "",
  ]);
}

function reportSiblingConflicts(context, node, target, resolved, fallback, reported, optionsArg) {
  for (const conflict of findSiblingOptionConflicts(optionsArg, target, context.sourceCode)) {
    const custom =
      conflict.entry.message ||
      (target.requiredProperties.length === 0 ? target.message || fallback : "");
    if (!rememberKey(reported, node, siblingConflictKey(target, conflict, custom))) continue;
    if (custom) context.report({ node, messageId: "customOptions", data: { message: custom } });
    else
      context.report({
        node,
        messageId: resolved ? "forbiddenSiblingOption" : "forbiddenObjectOption",
        data: {
          calleeName: resolved?.calleeName,
          optionPath: conflict.optionPath,
          whenPath: conflict.whenPath,
          whenValue: conflict.whenValue,
        },
      });
  }
}

function reportMissing(context, node, target, resolved, suppressed, fallback, reported, args) {
  if (suppressed(node)) return;
  const optionsArg = argumentAt(args, target.optionsPosition - 1);
  reportSiblingConflicts(context, node, target, resolved, fallback, reported, optionsArg);
  const key = requirementKey(target, fallback);
  const tooMany = exceedsMaxArguments(target, args);
  const badValues = invalidValueProperties(optionsArg, target, context.sourceCode);
  const requiresKeys = target.requiredProperties.length > 0;
  const present = requiresKeys ? hasRequiredOptions(optionsArg, target, context.sourceCode) : true;
  if (present && !tooMany && badValues.length === 0) return;
  if (!rememberKey(reported, node, key)) return;
  if (present) {
    context.report({
      node,
      messageId: tooMany ? "tooManyArguments" : "invalidOptionValue",
      data: {
        calleeName: resolved.calleeName,
        maxArguments: String(target.maxArguments),
        properties: badValues.join(", "),
      },
    });
    return;
  }
  const custom = target.message || fallback;
  if (custom) {
    context.report({ node, messageId: "customOptions", data: { message: custom } });
    return;
  }
  context.report({
    node,
    messageId: "missingOptions",
    data: {
      source: resolved.source,
      calleeName: resolved.calleeName,
      optionsPosition: String(target.optionsPosition),
      propertyMatch: target.propertyMatch,
      requiredProperties: target.requiredProperties.join(", "),
    },
  });
}

module.exports = { reportMissing, reportSiblingConflicts };
