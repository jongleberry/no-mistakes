"use strict";

const { locatorParameter } = require("./test-parameter-types");
const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { literalString } = require("./ast-property-name");
const { findContainingFunction, unwrapExpression } = require("./async-ast");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { isLocatorMethod } = require("./playwright-locator-catalog");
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

function keyArgument(call, context, fixtures, modules) {
  const bindings = new Map();
  for (let fn = findContainingFunction(call); fn; fn = findContainingFunction(fn)) {
    for (const [variable, value] of fixtures.get(fn) ?? []) bindings.set(variable, value);
  }
  const kinds = new Map();
  function receiverKind(expression) {
    const node = unwrapExpression(expression);
    if (!node) return undefined;
    if (node.type === "ConditionalExpression") {
      const left = receiverKind(node.consequent);
      const right = receiverKind(node.alternate);
      if (left === right) return left;
      // Keyboard and locator share press(key), but only a locator can chain.
      if (left && right && left !== "page" && right !== "page") return "keyOnly";
      return undefined;
    }
    if (node.type === "Identifier") {
      const variable = variableFor(node, context);
      if (locatorParameter(variable, context, modules)) return "locator";
      if (kinds.has(variable)) return kinds.get(variable);
      const alias = resolveAlias(node, context, new Set());
      if (alias && unwrapExpression(alias.init)?.type !== "AwaitExpression") {
        // Break cycles and avoid expanding shared conditional branches repeatedly.
        kinds.set(variable, undefined);
        const kind = aliasKind(alias);
        kinds.set(variable, kind);
        return kind;
      }
    }
    const receiver = valueOf(node, context, bindings);
    if (receiver?.kind === "page") return "page";
    if (receiver?.kind === "locator") return "locator";
    if (receiver?.device === "keyboard") return "keyboard";
    return derivedKind(node);
  }
  // A conditional of two traced pages is not a value, so derive keyboards
  // and locators from it here. Only proven locators support further chaining.
  function derivedKind(node) {
    if (node.type === "MemberExpression" && !node.optional) {
      return navigationMemberName(node, context) === "keyboard" &&
        receiverKind(node.object) === "page"
        ? "keyboard"
        : undefined;
    }
    if (node.type !== "CallExpression" || node.optional) return undefined;
    const callee = unwrapExpression(node.callee);
    if (callee?.type !== "MemberExpression" || callee.optional) return undefined;
    const kind = receiverKind(callee.object);
    return isLocatorMethod(navigationMemberName(callee, context), kind) ? "locator" : undefined;
  }
  function aliasKind(alias) {
    if (alias.kind === "init") return receiverKind(alias.init);
    if (alias.key === "keyboard" && receiverKind(alias.declarator.init) === "page")
      return "keyboard";
  }
  const kind = receiverKind(unwrapExpression(call.callee).object);
  if (kind) return call.arguments[kind === "page" ? 1 : 0];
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
          const key = keyArgument(call, context, fixtures, modules);
          if (chord(key) && !suppressed(call) && !suppressed(key))
            context.report({ node: key, messageId: "portable" });
        }
      },
    };
  },
);
