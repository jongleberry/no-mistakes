"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberName } = require("./playwright-static-call");
const { isExpect, valueOf } = require("./playwright-navigation-bindings");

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
  const method = memberName(callee);
  if (!method || callee.optional) return null;
  const receiver = valueOf(callee.object, context, bindings);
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
  if (
    assertion?.type !== "CallExpression" ||
    assertion.optional ||
    !isExpect(assertion.callee, context)
  )
    return null;
  const subject = valueOf(assertion.arguments[0], context, bindings);
  if (subject?.kind === "page" && method === "toHaveURL") {
    return { kind: negated ? "assertion" : "urlAssertion", page: subject.page };
  }
  if (
    (subject?.kind === "page" && (method === "toHaveTitle" || method === "toHaveScreenshot")) ||
    (subject?.kind === "locator" && (LOCATOR_MATCHERS.has(method) || method === "toHaveScreenshot"))
  )
    return { kind: "assertion", page: subject.page };
  return null;
}

function applyEvent(flow, event, site, report) {
  const { kind, page } = event;
  if (kind === "action") {
    flow.actions.add(page);
    return;
  }
  if (
    kind === "navigation" ||
    ((kind === "urlWait" || kind === "urlAssertion") && flow.actions.has(page))
  ) {
    for (const pending of flow.pending) report(pending.site);
    flow.pending.clear();
    flow.pending.add({ site, page });
    flow.actions.delete(page);
  } else if (kind !== "urlWait") {
    for (const pending of flow.pending) {
      if (pending.page === page) flow.pending.delete(pending);
    }
  }
}

module.exports = { applyEvent, navigationEvent };
