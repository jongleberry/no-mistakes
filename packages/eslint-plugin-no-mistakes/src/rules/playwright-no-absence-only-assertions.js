"use strict";

const { options, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { invokedCallbackArgs, resolveLocalFunction } = require("./playwright-absence-local");
const { createAssertionClassifier } = require("./playwright-absence-matchers");
const { createBrowserBindings } = require("./playwright-browser-bindings");

const RULE_ID = "playwright-no-absence-only-assertions";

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

    function matchesPositiveHelperRef(expr) {
      if (positiveHelpers.size === 0) return false;
      const target = unwrapExpression(expr);
      if (target.type === "Identifier") return positiveHelpers.has(target.name);
      if (target.type === "MemberExpression") {
        const key = memberKey(target);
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

      function walkInvokedRef(expr) {
        const target = unwrapExpression(expr);
        if (matchesPositiveHelperRef(target)) {
          hasPositive = true;
          return;
        }
        walkFunction(
          isFunction(target)
            ? target
            : resolveLocalFunction(target, context, memberKey, propertyKey),
        );
      }

      function walk(node, parent) {
        if (hasPositive) return;
        if (isFunction(node)) {
          if (visitedFns.has(node) || parent.type !== "CallExpression" || parent.callee !== node) {
            return;
          }
          visitedFns.add(node);
        }
        if (node.type === "CallExpression") {
          if (isSkippedStep(node)) return;
          const classified = classifyAssertion(node);
          if (classified) {
            if (classified.kind === "positive") hasPositive = true;
            else if (classified.kind === "absence") absences.add(classified.label);
            else if (classified.kind === "retry" && classified.callback) {
              walkInvokedRef(classified.callback);
            }
            return;
          }
          if (matchesPositiveHelperRef(node.callee)) {
            hasPositive = true;
            return;
          }
          walkFunction(bindings.extractStepTarget(node));
          if (hasPositive) return;
          walkFunction(resolveLocalFunction(node.callee, context, memberKey, propertyKey));
          if (hasPositive) return;
          for (const arg of invokedCallbackArgs(node, memberKey)) {
            walkInvokedRef(arg);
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

    const describeBodies = new Set();
    const beforeEachCalls = [];
    const tests = [];

    return {
      CallExpression(node) {
        const describeFn = bindings.extractDescribeTarget(node);
        if (describeFn?.body?.type === "BlockStatement") describeBodies.add(describeFn.body);
        const hookFn = bindings.extractBeforeEachTarget(node);
        if (hookFn) beforeEachCalls.push({ node, fn: hookFn });
        const target = bindings.extractCallTarget(node, { includeHooks: false });
        if (target?.kind === "fn" && !suppressed(node)) tests.push({ node, fn: target.fn });
      },
      "Program:exit"(program) {
        if (tests.length === 0) return;
        const hooksByScope = new Map();
        for (const { node, fn } of beforeEachCalls) {
          const scope = node.parent?.type === "ExpressionStatement" ? node.parent.parent : null;
          if (scope !== program && !describeBodies.has(scope)) continue;
          const list = hooksByScope.get(scope);
          if (list) list.push(fn);
          else hooksByScope.set(scope, [fn]);
        }
        const scopeSummaries = new Map();
        function summarizeScope(scope) {
          if (!hooksByScope.has(scope)) return null;
          if (!scopeSummaries.has(scope)) {
            const absences = new Set();
            let hasPositive = false;
            for (const hookFn of hooksByScope.get(scope)) {
              const result = analyzeTest(hookFn);
              if (result.hasPositive) {
                hasPositive = true;
                break;
              }
              for (const label of result.absences) absences.add(label);
            }
            scopeSummaries.set(scope, { absences, hasPositive });
          }
          return scopeSummaries.get(scope);
        }
        function summarizeEnclosingHooks(node, absences) {
          for (let cur = node.parent; cur; cur = cur.parent) {
            if (cur !== program && !describeBodies.has(cur)) continue;
            const summary = summarizeScope(cur);
            if (!summary) continue;
            if (summary.hasPositive) return true;
            for (const label of summary.absences) absences.add(label);
          }
          return false;
        }
        for (const { node, fn } of tests) {
          const { absences, hasPositive } = analyzeTest(fn);
          if (hasPositive || summarizeEnclosingHooks(node, absences) || absences.size === 0) {
            continue;
          }
          context.report({
            node,
            messageId: "absenceOnlyAssertions",
            data: { matchers: [...absences].sort().join(", ") },
          });
        }
      },
    };
  },
);
