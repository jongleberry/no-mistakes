"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { importedFunction } = require("./async-consumer-imported-proof");
const { localFunction } = require("./async-consumer-local-proof");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { bindArgument, fixtureBindings, valueOf } = require("./playwright-navigation-bindings");
const { applyEvent, navigationEvent } = require("./playwright-navigation-events");

const RULE_ID = "playwright-assert-after-navigation";

function emptyFlow() {
  return { pending: new Set(), actions: new Set() };
}

function join(left, right) {
  if (!left || !right) return left || right;
  return {
    pending: new Set([...left.pending, ...right.pending]),
    actions: new Set([...left.actions].filter((page) => right.actions.has(page))),
  };
}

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
    const modules = new Set(["@playwright/test"]);
    const { extractCallTarget, extractStepTarget } = createBrowserBindings(context, modules);
    const imports = { sources: null };
    const reported = new Set();
    const calls = [];

    function report(node) {
      if (reported.has(node) || suppressed(node)) return;
      reported.add(node);
      context.report({ node, messageId: "missingAssertion" });
    }

    const active = new Set();
    const registrars = new Map([[context, extractStepTarget]]);

    function inspect(fn, scope, bindings, flow, importSite, settled) {
      if (active.has(fn) || fn.generator || active.size >= 32) return flow;
      active.add(fn);
      let returned = null;

      function expression(node, current, waits = false) {
        node = unwrapExpression(node);
        if (node?.type === "AwaitExpression") return expression(node.argument, current, true);
        if (node?.type !== "CallExpression" || node.optional) return current;
        const event = waits && navigationEvent(node, scope, bindings);
        if (event) {
          applyEvent(current, event, importSite ?? node, report);
          return current;
        }
        if (waits) {
          if (!registrars.has(scope)) {
            registrars.set(scope, createBrowserBindings(scope, modules).extractStepTarget);
          }
          const step = registrars.get(scope)(node);
          if (step) return inspect(step, scope, bindings, current, importSite, true);
        }
        const callee = unwrapExpression(node.callee);
        const local = isFunction(callee) ? callee : localFunction(callee, scope);
        const target = local
          ? { fn: local, context: scope }
          : callee.type === "Identifier" && importedFunction(callee, scope, imports);
        if (!target || (target.fn.async && !waits)) return current;
        const args = new Map(bindings);
        for (const [index, param] of target.fn.params.entries()) {
          bindArgument(
            param,
            valueOf(node.arguments[index], scope, bindings),
            args,
            target.context,
          );
        }
        // A failing helper can end a path before the caller's next statement.
        return inspect(
          target.fn,
          target.context,
          args,
          current,
          importSite ?? (target.context !== context ? node : null),
          waits,
        );
      }

      function statement(node, current) {
        if (!current) return null;
        switch (node.type) {
          case "BlockStatement":
            for (const child of node.body) current = statement(child, current);
            return current;
          case "ExpressionStatement":
            return expression(node.expression, current);
          case "VariableDeclaration":
            for (const declaration of node.declarations) {
              current = expression(declaration.init, current);
              if (!current) break;
            }
            return current;
          case "IfStatement": {
            const afterTest = expression(node.test, current);
            if (!afterTest) return null;
            const alternate = {
              pending: new Set(afterTest.pending),
              actions: new Set(afterTest.actions),
            };
            return join(
              statement(node.consequent, afterTest),
              node.alternate ? statement(node.alternate, alternate) : alternate,
            );
          }
          case "ReturnStatement":
            returned = join(returned, expression(node.argument, current, settled));
            return null;
          case "ThrowStatement":
            return null;
          case "EmptyStatement":
          case "FunctionDeclaration":
            return current;
          default:
            return emptyFlow();
        }
      }

      const end =
        fn.body.type === "BlockStatement"
          ? statement(fn.body, flow)
          : expression(fn.body, flow, settled);
      active.delete(fn);
      return join(returned, end);
    }

    return {
      CallExpression(node) {
        calls.push(node);
      },
      "Program:exit"() {
        for (const call of calls) {
          const target = extractCallTarget(call, { includeHooks: false });
          if (target?.kind !== "fn") continue;
          const flow = inspect(
            target.fn,
            context,
            fixtureBindings(target.fn, context),
            emptyFlow(),
            null,
            true,
          );
          for (const pending of flow?.pending ?? []) report(pending.site);
        }
      },
    };
  },
);
