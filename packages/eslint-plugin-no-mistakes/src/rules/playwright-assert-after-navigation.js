"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const {
  bindArgument,
  fixtureBindings,
  identityCallback,
  opaqueArgumentPages,
  valueOf,
} = require("./playwright-navigation-bindings");
const { argumentAt } = require("./logical-call");
const { completePromiseAll, promiseAllMembers } = require("./playwright-navigation-concurrency");
const { deferredUrlWait, navigationEvent } = require("./playwright-navigation-events");
const {
  applyEvent,
  awaitedCallOperands,
  copyFlow,
  emptyFlow,
  joinFlows,
  shortCircuitFlows,
  shortCircuitOperator,
} = require("./playwright-navigation-flow");

const RULE_ID = "playwright-assert-after-navigation";
const MAX_TEST_HELPER_INSPECTIONS = 512;
const MAX_FILE_HELPER_INSPECTIONS = 8192;

module.exports = rule(
  {
    type: "problem",
    docs: { description: "require a web-first assertion after navigation", recommended: false },
    schema: [],
    messages: {
      missingAssertion:
        "Add an awaited web-first assertion on the destination before the next navigation or the end of the test.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const { extractCallTarget, extractStepTarget } = createBrowserBindings(
      context,
      new Set(["@playwright/test"]),
    );
    const reported = new Set();
    const calls = [];

    function report(node) {
      if (reported.has(node) || suppressed(node)) return;
      reported.add(node);
      context.report({ node, messageId: "missingAssertion" });
    }

    const active = new Set();
    const fileBudget = { remaining: MAX_FILE_HELPER_INSPECTIONS };

    function inspect(fn, bindings, flows, settled, concurrent, budget) {
      if (active.has(fn) || fn.generator || active.size >= 32) return flows;
      if (active.size > 0) {
        if (budget.remaining <= 0 || fileBudget.remaining <= 0) return flows;
        budget.remaining -= 1;
        fileBudget.remaining -= 1;
      }
      active.add(fn);
      let returned = [];

      function expression(node, current, waits = false, member = concurrent, skipOperands = false) {
        if (node?.type === "ChainExpression") return current;
        node = unwrapExpression(node);
        if (node?.type === "AwaitExpression") {
          return skipOperands ? current : expression(node.argument, current, true, member);
        }
        const operator = shortCircuitOperator(node);
        if (operator) {
          const afterLeft = skipOperands ? current : expression(node.left, current, false, member);
          return shortCircuitFlows(operator, node.left, afterLeft, (rightFlow) =>
            expression(node.right, rightFlow, waits, member, skipOperands),
          );
        }
        if (node?.type === "AssignmentExpression") {
          return expression(node.right, current, waits, member, skipOperands);
        }
        if (node?.type === "SequenceExpression") {
          const last = node.expressions.length - 1;
          if (skipOperands) {
            return expression(node.expressions[last], current, waits, member, true);
          }
          for (const [i, item] of node.expressions.entries()) {
            current = expression(item, current, i === last && waits, member);
          }
          return current;
        }
        if (node?.type === "ConditionalExpression") {
          const afterTest = skipOperands ? current : expression(node.test, current, false, member);
          const alternate = afterTest.map(copyFlow);
          return joinFlows(
            expression(node.consequent, afterTest, waits, member, skipOperands),
            expression(node.alternate, alternate, waits, member, skipOperands),
          );
        }
        const emit = member
          ? (pending) => member.expired.add(pending)
          : (pending) => report(pending.site);
        if (waits && node?.type === "Identifier") {
          const event = deferredUrlWait(node, context, bindings);
          if (event) {
            for (const flow of current) applyEvent(flow, event, node, emit, member);
          }
          return current;
        }
        if (node?.type !== "CallExpression" || node.optional) return current;
        if (!skipOperands) current = awaitedCallOperands(node, current, member, expression);
        if (current.length === 0) return current;
        const event = waits && navigationEvent(node, context, bindings);
        if (event) {
          for (const flow of current) applyEvent(flow, event, node, emit, member);
          return current;
        }
        if (waits) {
          const members = promiseAllMembers(node, context);
          if (members) return completePromiseAll(members, current, expression, emit, member);
          const step = extractStepTarget(node);
          if (step) return inspect(step, bindings, current, true, member, budget);
        }
        const callee = unwrapExpression(node.callee);
        const target = isFunction(callee) ? callee : localFunction(callee, context);
        if (!target) {
          for (const page of waits ? opaqueArgumentPages(node, context, bindings) : []) {
            for (const flow of current)
              applyEvent(flow, { kind: "opaque", page }, node, emit, member);
          }
          return current;
        }
        if (target.async && !waits) return current;
        const args = new Map(bindings);
        for (const [index, param] of target.params.entries()) {
          const argument = argumentAt(node.arguments, index);
          const value =
            param.type === "AssignmentPattern" &&
            (argument === undefined || isDefinitelyUndefinedValue(argument, context.sourceCode))
              ? valueOf(param.right, context, args)
              : valueOf(argument, context, bindings);
          bindArgument(param, value, args, context);
        }
        // A failing helper can end a path before the caller's next statement.
        return inspect(target, args, current, waits, member, budget);
      }

      function statement(node, current) {
        if (current.length === 0) return current;
        switch (node.type) {
          case "BlockStatement":
            for (const child of node.body) current = statement(child, current);
            return current;
          case "ExpressionStatement":
            return expression(node.expression, current);
          case "VariableDeclaration":
            for (const declaration of node.declarations) {
              current = expression(declaration.init, current);
              if (current.length === 0) return current;
            }
            return current;
          case "IfStatement": {
            const afterTest = expression(node.test, current);
            const alternate = afterTest.map(copyFlow);
            return joinFlows(
              statement(node.consequent, afterTest),
              node.alternate ? statement(node.alternate, alternate) : alternate,
            );
          }
          case "ReturnStatement":
            returned = joinFlows(returned, expression(node.argument, current, settled));
            return [];
          case "ThrowStatement":
            return [];
          default:
            return current;
        }
      }

      const end =
        fn.body.type === "BlockStatement"
          ? statement(fn.body, flows)
          : expression(fn.body, flows, settled);
      active.delete(fn);
      return joinFlows(returned, end);
    }

    return {
      CallExpression(node) {
        calls.push(node);
      },
      "Program:exit"() {
        for (const call of calls) {
          const target = extractCallTarget(call, { includeHooks: false });
          const fn = target?.kind === "fn" ? target.fn : identityCallback(target?.node, context);
          if (fn) {
            const flows = inspect(
              fn,
              fixtureBindings(fn, context),
              [emptyFlow()],
              true,
              undefined,
              { remaining: MAX_TEST_HELPER_INSPECTIONS },
            );
            for (const flow of flows) {
              for (const pending of flow.pending) report(pending.site);
            }
          }
        }
      },
    };
  },
);
