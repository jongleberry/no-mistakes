"use strict";

const { receiverBindings, returnsLocator } = require("./playwright-local-receivers");
const { typedReceiver } = require("./test-parameter-types");
const { registrationModules, registrationSchema } = require("./playwright-registration");
const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { literalString } = require("./ast-property-name");
const { unwrapExpression } = require("./async-ast");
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
  const bindings = receiverBindings(call, context, fixtures, modules);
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
      if (typedReceiver(variable, "Locator", context, modules)) return "locator";
      if (typedReceiver(variable, "Page", context, modules)) return "page";
      if (kinds.has(variable)) return kinds.get(variable);
      const alias = resolveAlias(node, context, new Set());
      if (alias && (unwrapExpression(alias.init)?.type !== "AwaitExpression" || opens(alias))) {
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
  // What `await x.newContext()` or `await x.newPage()` opens on a known browser or context.
  function openedKind(node, seen = new Set()) {
    const call = unwrapExpression(node.argument);
    if (call?.type !== "CallExpression" || call.optional) return undefined;
    const callee = unwrapExpression(call.callee);
    if (callee?.type !== "MemberExpression" || callee.optional) return undefined;
    const method = navigationMemberName(callee, context);
    const owner = ownerKind(callee.object, seen);
    if (method === "newContext" && owner === "browser") return "context";
    if (method === "newPage" && (owner === "browser" || owner === "context")) return "page";
  }
  function ownerKind(expression, seen) {
    const node = unwrapExpression(expression);
    if (node?.type === "AwaitExpression") return openedKind(node, seen);
    const kind = valueOf(node, context, bindings)?.kind;
    if (kind || node?.type !== "Identifier") return kind;
    const alias = resolveAlias(node, context, seen);
    return alias?.kind === "init" ? ownerKind(alias.init, seen) : undefined;
  }
  function opens(alias) {
    return alias.kind === "init" && openedKind(unwrapExpression(alias.init)) === "page";
  }
  // A conditional of two traced pages is not a value, so derive keyboards
  // and locators from it here. Only proven locators support further chaining.
  function derivedKind(node) {
    if (node.type === "AwaitExpression") return openedKind(node) === "page" ? "page" : undefined;
    if (node.type === "MemberExpression" && !node.optional) {
      return navigationMemberName(node, context) === "keyboard" &&
        receiverKind(node.object) === "page"
        ? "keyboard"
        : undefined;
    }
    if (node.type !== "CallExpression" || node.optional) return undefined;
    const callee = unwrapExpression(node.callee);
    if (returnsLocator(callee, context, modules, bindings)) return "locator";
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
    schema: registrationSchema({
      pageCallbackFixtures: {
        type: "array",
        items: { type: "string", minLength: 1 },
        uniqueItems: true,
      },
    }),
    messages: { portable: "Use ControlOrMeta instead of Meta in portable Playwright shortcuts." },
  },
  (context) => {
    const suppressed = ruleSuppression(context, "playwright-no-meta-chord");
    if (suppressed.file) return {};
    const modules = registrationModules(context);
    const { extractCallTarget } = createBrowserBindings(context, modules, { navigation: true });
    const fixtures = new Map();
    const presses = [];
    return {
      CallExpression(node) {
        const target = extractCallTarget(node);
        if (target?.kind === "fn")
          fixtures.set(
            target.fn,
            fixtureBindings(target.fn, context, context.options[0]?.pageCallbackFixtures),
          );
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
