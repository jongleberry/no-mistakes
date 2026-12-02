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
    return { kind: "urlAssertion", confirmsAction: !negated, page: subject.page };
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
  const confirmsAction = kind === "urlWait" || event.confirmsAction;
  if (kind === "action") {
    flow.actions.add(page);
    return;
  }
  if (kind === "navigation" || (confirmsAction && flow.actions.has(page))) {
    for (const pending of flow.pending) report(pending.site);
    flow.pending.clear();
    flow.pending.add({ site, page, allowsUrlAssertion: kind === "navigation" });
    flow.actions.delete(page);
  } else if (kind !== "urlWait") {
    for (const pending of flow.pending) {
      if (pending.page === page && (kind !== "urlAssertion" || pending.allowsUrlAssertion)) {
        flow.pending.delete(pending);
      }
    }
  }
}

function copyFlows(flows) {
  return flows.map(({ pending, actions }) => ({
    pending: new Set(pending),
    actions: new Set(actions),
  }));
}

function joinFlows(left, right) {
  if (left.length === 0 || right.length === 0) return left.length ? left : right;
  const joined = [];
  for (const flow of [...left, ...right]) {
    // URL checks depend on which actions ran on the same path.
    const actions = [...flow.actions];
    const match = joined.find(
      (candidate) =>
        candidate.actions.size === actions.length &&
        actions.every((page) => candidate.actions.has(page)),
    );
    if (match) {
      for (const pending of flow.pending) match.pending.add(pending);
    } else if (joined.length < 32) {
      joined.push(flow);
    }
  }
  return joined;
}

module.exports = { applyEvent, copyFlows, joinFlows, navigationEvent };
