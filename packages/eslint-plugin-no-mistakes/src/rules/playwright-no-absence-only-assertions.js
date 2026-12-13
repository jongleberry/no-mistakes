"use strict";

const { options, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { createAssertionClassifier } = require("./playwright-absence-matchers");
const { createBrowserBindings } = require("./playwright-browser-bindings");

const RULE_ID = "playwright-no-absence-only-assertions";

function resolveLocalFunction(node, context, seen = new Set()) {
  const target = unwrapExpression(node);
  if (target.type !== "Identifier") return null;
  const variable = resolveVariable(target, context);
  if (!variable || seen.has(variable) || variable.defs.length !== 1) return null;
  const [def] = variable.defs;
  if (def.type === "FunctionName") {
    return variable.references.some((ref) => ref.isWrite() && !ref.init) ? null : def.node;
  }
  if (
    def.type === "Variable" &&
    def.node.id.type === "Identifier" &&
    def.node.init &&
    !isReassigned(target, context)
  ) {
    const init = unwrapExpression(def.node.init);
    if (isFunction(init)) return init;
    const next = new Set(seen);
    next.add(variable);
    return resolveLocalFunction(init, context, next);
  }
  return null;
}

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

      function walk(node, parent) {
        if (hasPositive) return;
        if (isFunction(node)) {
          if (visitedFns.has(node) || !isInlineCallCallback(node, parent)) return;
          visitedFns.add(node);
        }
        if (node.type === "CallExpression") {
          const classified = classifyAssertion(node);
          if (classified) {
            if (classified.kind === "positive") hasPositive = true;
            else if (classified.kind === "absence") absences.add(classified.label);
            return;
          }
          if (matchesPositiveHelper(node)) {
            hasPositive = true;
            return;
          }
          const stepFn = bindings.extractStepTarget(node);
          if (stepFn && !visitedFns.has(stepFn)) {
            visitedFns.add(stepFn);
            walk(stepFn.body, stepFn);
            if (hasPositive) return;
          }
          const localFn = resolveLocalFunction(node.callee, context);
          if (localFn && !visitedFns.has(localFn)) {
            visitedFns.add(localFn);
            walk(localFn.body, localFn);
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
