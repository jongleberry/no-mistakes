"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { literalString } = require("./ast-property-name");
const { findContainingFunction, unwrapExpression } = require("./async-ast");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { isNavigationLocator } = require("./playwright-locator-catalog");
const {
  fixtureBindings,
  navigationMemberName,
  valueOf,
} = require("./playwright-navigation-bindings");
const { resolveAlias, variableFor } = require("./playwright-static-call-alias");
const { memberName } = require("./test-message-expect");

function chord(node) {
  const parts = literalString(node)?.split("+");
  return parts?.slice(0, -1).includes("Meta");
}

function keyArgument(call, context, fixtures) {
  const bindings = new Map();
  for (let fn = findContainingFunction(call); fn; fn = findContainingFunction(fn)) {
    for (const [variable, value] of fixtures.get(fn) ?? []) bindings.set(variable, value);
  }
  const positions = new Map();
  function position(expression) {
    const node = unwrapExpression(expression);
    if (!node) return undefined;
    if (node.type === "ConditionalExpression") {
      const left = position(node.consequent);
      return left === position(node.alternate) ? left : undefined;
    }
    if (node.type === "Identifier") {
      const variable = variableFor(node, context);
      if (positions.has(variable)) return positions.get(variable);
      const alias = resolveAlias(node, context, new Set());
      if (alias && unwrapExpression(alias.init)?.type !== "AwaitExpression") {
        // Break cycles and avoid expanding shared conditional branches repeatedly.
        positions.set(variable, undefined);
        const index = aliasPosition(alias);
        positions.set(variable, index);
        return index;
      }
    }
    const receiver = valueOf(node, context, bindings);
    if (receiver?.kind === "page") return 1;
    if (receiver?.kind === "locator" || receiver?.device === "keyboard") return 0;
    return derivedPosition(node);
  }
  // A conditional of two traced pages is not a value, so derive keyboards
  // and locators from it here. Mixed or unknown branches have no position.
  function derivedPosition(node) {
    if (node.type === "MemberExpression" && !node.optional) {
      return navigationMemberName(node, context) === "keyboard" && position(node.object) === 1
        ? 0
        : undefined;
    }
    if (node.type !== "CallExpression" || node.optional) return undefined;
    const callee = unwrapExpression(node.callee);
    if (callee?.type !== "MemberExpression" || callee.optional) return undefined;
    if (!isNavigationLocator(navigationMemberName(callee, context), "page")) return undefined;
    const object = unwrapExpression(callee.object);
    const from = position(object);
    if (from === 1) return 0;
    return from === 0 && object.type === "CallExpression" ? 0 : undefined;
  }
  function aliasPosition(alias) {
    if (alias.kind === "init") return position(alias.init);
    if (alias.key === "keyboard" && position(alias.declarator.init) === 1) return 0;
  }
  const index = position(unwrapExpression(call.callee).object);
  return call.arguments[index];
}

module.exports = rule(
  {
    type: "problem",
    docs: { description: "prefer portable Playwright key chords", recommended: false },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          registrationPackages: {
            type: "array",
            items: { type: "string", minLength: 1 },
            uniqueItems: true,
          },
        },
      },
    ],
    messages: { portable: "Use ControlOrMeta instead of Meta in portable Playwright shortcuts." },
  },
  (context) => {
    const suppressed = ruleSuppression(context, "playwright-no-meta-chord");
    if (suppressed.file) return {};
    const modules = new Set(context.options[0]?.registrationPackages ?? ["@playwright/test"]);
    const { extractCallTarget } = createBrowserBindings(context, modules, { navigation: true });
    const fixtures = new Map();
    const presses = [];
    return {
      CallExpression(node) {
        const target = extractCallTarget(node);
        if (target?.kind === "fn") fixtures.set(target.fn, fixtureBindings(target.fn, context));
        if (memberName(node.callee) === "press" && node.arguments.slice(0, 2).some(chord))
          presses.push(node);
      },
      "Program:exit"() {
        for (const call of presses) {
          const key = keyArgument(call, context, fixtures);
          if (chord(key) && !suppressed(call) && !suppressed(key))
            context.report({ node: key, messageId: "portable" });
        }
      },
    };
  },
);
