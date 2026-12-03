"use strict";

const { unwrapExpression } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");
const { memberName } = require("./playwright-static-call");
const { expectOrigin, navigationMemberName, valueOf } = require("./playwright-navigation-bindings");

const ACTIONS = new Set([
  "check",
  "click",
  "dblclick",
  "dragAndDrop",
  "dragTo",
  "fill",
  "hover",
  "press",
  "selectOption",
  "setChecked",
  "tap",
  "type",
  "uncheck",
]);
const LOCATOR_MATCHERS = new Set([
  "toBeAttached",
  "toBeChecked",
  "toBeDisabled",
  "toBeEditable",
  "toBeEmpty",
  "toBeEnabled",
  "toBeFocused",
  "toBeHidden",
  "toBeInViewport",
  "toBeVisible",
  "toContainClass",
  "toContainText",
  "toHaveAccessibleDescription",
  "toHaveAccessibleErrorMessage",
  "toHaveAccessibleName",
  "toHaveAttribute",
  "toHaveClass",
  "toHaveCount",
  "toHaveCSS",
  "toHaveId",
  "toHaveJSProperty",
  "toHaveRole",
  "toHaveText",
  "toHaveValue",
  "toHaveValues",
  "toMatchAriaSnapshot",
]);

function navigationEvent(call, context, bindings) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type !== "MemberExpression" || callee.optional) return null;
  const receiver = valueOf(callee.object, context, bindings);
  const method = receiver?.page ? navigationMemberName(callee, context) : memberName(callee);
  if (!method) return null;
  if (receiver?.page) {
    if (ACTIONS.has(method)) return { kind: "action", page: receiver.page };
    if (receiver.kind === "page" && method === "goto") {
      return { kind: "navigation", page: receiver.page };
    }
    if (receiver.kind === "page" && method === "waitForURL") {
      return { kind: "urlWait", page: receiver.page };
    }
  }
  const negated = memberName(callee.object) === "not";
  const assertion = unwrapExpression(
    negated ? unwrapExpression(callee.object).object : callee.object,
  );
  if (assertion?.type !== "CallExpression" || assertion.optional) return null;
  const origin = expectOrigin(assertion.callee, context);
  if (!origin) return null;
  const subject = valueOf(assertion.arguments[0], context, bindings);
  if (subject?.kind === "page" && method === "toHaveURL") {
    return origin === "opaque"
      ? { kind: "opaque", page: subject.page }
      : { kind: "urlAssertion", confirmsAction: !negated, page: subject.page };
  }
  if (
    (subject?.kind === "page" && (method === "toHaveTitle" || method === "toHaveScreenshot")) ||
    (subject?.kind === "locator" && (LOCATOR_MATCHERS.has(method) || method === "toHaveScreenshot"))
  )
    return { kind: origin === "opaque" ? "opaque" : "assertion", page: subject.page };
  return null;
}

function deferredUrlWait(node, context, bindings, seen = new Set()) {
  const init = unwrapExpression(stableConstInitializer(node, context, seen));
  if (init?.type === "Identifier") return deferredUrlWait(init, context, bindings, seen);
  if (init?.type !== "CallExpression" || init.optional) return null;
  const event = navigationEvent(init, context, bindings);
  return event?.kind === "urlWait" ? event : null;
}

module.exports = { deferredUrlWait, navigationEvent };
