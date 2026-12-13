"use strict";

const { options, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveLocalFunction } = require("./playwright-absence-local");
const { createAssertionClassifier } = require("./playwright-absence-matchers");
const { createBrowserBindings } = require("./playwright-browser-bindings");

const RULE_ID = "playwright-no-absence-only-assertions";

function isInlineCallCallback(node, parent) {
  return (
    parent.type === "CallExpression" && (parent.callee === node || parent.arguments.includes(node))
  );
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "disallow Playwright tests whose only assertions check element absence",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          registrationPackages: {
            type: "array",
            items: { type: "string", pattern: "\\S" },
            uniqueItems: true,
          },
          positiveAssertionHelpers: {
            type: "array",
            items: { type: "string", pattern: "\\S" },
            uniqueItems: true,
          },
        },
      },
    ],
    messages: {
      absenceOnlyAssertions:
        "This Playwright test only asserts element absence ({{matchers}}). First assert positive UI state (such as a container, heading, menu, or sibling item being visible) before asserting absence; toHaveURL alone does not prove the UI rendered.",
    },
  },
  (context) => {
    const option = options(context);
    const modules = new Set(["@playwright/test", ...(option.registrationPackages ?? [])]);
    const positiveHelpers = new Set(option.positiveAssertionHelpers ?? []);
    const suppressed = ruleSuppression(context, RULE_ID);
    const bindings = createBrowserBindings(context, modules, { navigation: true });
    const { memberKey, propertyKey } = bindings;
    const classifyAssertion = createAssertionClassifier(context, modules, memberKey, propertyKey);
    const visitorKeys = context.sourceCode.visitorKeys;

    function isSkippedStep(callNode) {
      const callee = unwrapExpression(callNode.callee);
      return (
        callee.type === "MemberExpression" &&
        memberKey(callee) === "skip" &&
        Boolean(
          bindings.extractStepTarget({ callee: callee.object, arguments: callNode.arguments }),
        )
      );
    }

    function matchesPositiveHelper(callNode) {
      if (positiveHelpers.size === 0) return false;
      const callee = unwrapExpression(callNode.callee);
      if (callee.type === "Identifier") return positiveHelpers.has(callee.name);
      if (callee.type === "MemberExpression") {
        const key = memberKey(callee);
        return Boolean(key && positiveHelpers.has(key));
      }
      return false;
    }

    function analyzeTest(fn) {
      const absences = new Set();
      let hasPositive = false;
      const visitedFns = new Set([fn]);

      function walkFunction(targetFn) {
        if (!targetFn || visitedFns.has(targetFn)) return;
        visitedFns.add(targetFn);
        walk(targetFn.body, targetFn);
      }

      function walk(node, parent) {
        if (hasPositive) return;
        if (isFunction(node)) {
          if (visitedFns.has(node) || !isInlineCallCallback(node, parent)) return;
          visitedFns.add(node);
        }
        if (node.type === "CallExpression") {
          if (isSkippedStep(node)) return;
          const classified = classifyAssertion(node);
          if (classified) {
            if (classified.kind === "positive") hasPositive = true;
            else if (classified.kind === "absence") absences.add(classified.label);
            else if (classified.kind === "retry" && classified.callback) {
              const callback = unwrapExpression(classified.callback);
              walkFunction(
                isFunction(callback)
                  ? callback
                  : resolveLocalFunction(callback, context, memberKey, propertyKey),
              );
            }
            return;
          }
          if (matchesPositiveHelper(node)) {
            hasPositive = true;
            return;
          }
          walkFunction(bindings.extractStepTarget(node));
          if (hasPositive) return;
          walkFunction(resolveLocalFunction(node.callee, context, memberKey, propertyKey));
          if (hasPositive) return;
          for (const arg of node.arguments) {
            walkFunction(resolveLocalFunction(arg, context, memberKey, propertyKey));
            if (hasPositive) return;
          }
        }
        for (const key of visitorKeys[node.type] ?? []) {
          const value = node[key];
          if (Array.isArray(value)) {
            for (const child of value) {
              if (child && typeof child.type === "string") walk(child, node);
            }
          } else if (value && typeof value.type === "string") {
            walk(value, node);
          }
        }
      }

      walk(fn.body, fn);
      return { absences, hasPositive };
    }

    return {
      CallExpression(node) {
        const target = bindings.extractCallTarget(node, { includeHooks: false });
        if (target?.kind !== "fn" || suppressed(node)) return;
        const { absences, hasPositive } = analyzeTest(target.fn);
        if (absences.size === 0 || hasPositive) return;
        context.report({
          node,
          messageId: "absenceOnlyAssertions",
          data: { matchers: [...absences].sort().join(", ") },
        });
      },
    };
  },
);
