"use strict";

const { LOCATOR_MATCHERS } = require("./playwright-locator-catalog");
const { resolveVariable, staticImportSource } = require("./async-target-bindings");

const LOCATORS = new Set([
  "locator",
  "getByAltText",
  "getByLabel",
  "getByPlaceholder",
  "getByRole",
  "getByTestId",
  "getByText",
  "getByTitle",
  "filter",
  "first",
  "last",
  "nth",
]);
const ACTIONS = new Set([
  "check",
  "click",
  "dblclick",
  "dragAndDrop",
  "dragTo",
  "fill",
  "press",
  "pressSequentially",
  "selectOption",
  "setInputFiles",
  "tap",
  "type",
  "uncheck",
]);
const SHARED_MATCHERS = new Set(["toHaveScreenshot", "toMatchAriaSnapshot"]);
const PAGE_MATCHERS = new Set(["toHaveTitle", "toHaveURL"]);
const PAGE_READS = new Set(["title", "screenshot"]);
const NON_ACTIONS = new Set(["hover", "setChecked", "waitForLoadState", "waitForURL"]);
const KEYBOARD_ACTIONS = new Set(["down", "up", "press", "type", "insertText"]);

function imported(node, name, context) {
  if (node?.type !== "Identifier") return false;
  const def = resolveVariable(node, context)?.defs[0];
  return (
    staticImportSource(def) === "@playwright/test" &&
    def.node.type === "ImportSpecifier" &&
    def.node.imported.name === name
  );
}

function member(node) {
  return node?.type === "MemberExpression" && !node.computed && !node.optional ? node : null;
}

function call(node) {
  return node?.type === "CallExpression" && !node.optional ? node : null;
}

function directCall(node, page, context) {
  if (node?.type === "ChainExpression") {
    const expression = call(node.expression);
    const callee = expression?.callee;
    return callee?.type === "MemberExpression" &&
      !callee.computed &&
      callee.optional &&
      callee.property.name === "goto" &&
      subject(callee.object, page, context) === "page"
      ? { expression, callee }
      : null;
  }
  const expression = call(node);
  const callee = member(expression?.callee);
  return callee ? { expression, callee } : null;
}

function subject(node, page, context, frames = []) {
  if (node?.type === "Identifier" && resolveVariable(node, context) === page) return "page";
  const callee = member(call(node)?.callee);
  if (!callee) return null;
  const receiver = subject(callee.object, page, context, frames);
  if (!receiver) return null;
  const method = callee.property.name;
  if (method === "frameLocator" || (method === "contentFrame" && receiver === "locator")) {
    // Only equate repeated traversals when their selectors are statically known.
    const selector = node.arguments[0];
    frames.push(
      method === "frameLocator" &&
        receiver !== "locator" &&
        selector?.type === "Literal" &&
        typeof selector.value === "string"
        ? selector.value
        : node,
    );
    return "frame";
  }
  if (receiver === "frame" && ["first", "last", "nth"].includes(method)) {
    frames[frames.length - 1] = node;
    return "frame";
  }
  if (receiver === "locator" && ["and", "or"].includes(method)) {
    const other = [];
    return subject(node.arguments[0], page, context, other) === "locator" &&
      frames.length === other.length &&
      frames.every((frame, index) => frame === other[index])
      ? "locator"
      : null;
  }
  if (LOCATORS.has(method)) return "locator";
  if (receiver === "frame" && method === "owner") {
    frames.pop();
    return "locator";
  }
  if (receiver === "locator" && method === "describe") return "locator";
  return null;
}

function assertion(callee, page, context) {
  const object = member(callee.object);
  const expect = call(object?.property.name === "not" ? object.object : callee.object);
  if (!expect || !imported(expect.callee, "expect", context)) return null;
  const target = subject(expect.arguments[0], page, context);
  const matcher = callee.property.name;
  return (
    (target === "page" || target === "locator") &&
    (SHARED_MATCHERS.has(matcher) ||
      (target === "page" ? PAGE_MATCHERS.has(matcher) : LOCATOR_MATCHERS.has(matcher)))
  );
}

function trial(options) {
  if (options?.type !== "ObjectExpression") return false;
  let value = false;
  for (const property of options.properties) {
    if (property.type !== "Property" || property.computed) return null;
    if ((property.key.name ?? property.key.value) === "trial")
      value = property.value.value === true;
  }
  return value;
}

function directTestFlow(node, context) {
  if (!call(node) || !imported(node.callee, "test", context)) return null;
  const callback = node.arguments.at(-1);
  if (
    !["FunctionExpression", "ArrowFunctionExpression"].includes(callback?.type) ||
    callback.generator ||
    callback.body.type !== "BlockStatement"
  )
    return null;
  const fixtures = callback.params[0];
  if (fixtures?.type !== "ObjectPattern") return null;
  const binding = fixtures.properties.find(
    (property) =>
      property.type === "Property" &&
      !property.computed &&
      property.key.name === "page" &&
      property.value.type === "Identifier",
  );
  const page = binding && resolveVariable(binding.value, context);
  if (!page || page.references.some((reference) => reference.isWrite() && !reference.init))
    return null;

  const unchecked = [];
  let pending;
  let navigates = false;
  let acts = false;
  for (const statement of callback.body.body) {
    if (statement.type !== "ExpressionStatement") return null;
    const awaited = statement.expression.type === "AwaitExpression";
    const direct = directCall(
      awaited ? statement.expression.argument : statement.expression,
      page,
      context,
    );
    if (!direct) return null;
    const { expression, callee } = direct;
    const checked = assertion(callee, page, context);
    if (checked !== null) {
      if (checked && awaited) pending = undefined;
      continue;
    }
    const target = subject(callee.object, page, context);
    const method = callee.property.name;
    if (!target) {
      const receiver = member(callee.object);
      if (
        !awaited ||
        !KEYBOARD_ACTIONS.has(method) ||
        receiver?.property.name !== "keyboard" ||
        subject(receiver.object, page, context) !== "page"
      )
        return null;
      acts = true;
      continue;
    }
    if (target === "page" && method === "goto" && awaited) {
      if (pending) unchecked.push(pending);
      pending = expression;
      navigates = true;
    } else if (target === "page" && method === "waitForURL" && awaited) {
      pending = undefined;
    } else if (target !== "frame" && ACTIONS.has(method) && awaited) {
      const actionTrial = trial(expression.arguments.at(-1));
      if (actionTrial === null) return null;
      acts ||= !actionTrial;
    } else if (!(NON_ACTIONS.has(method) || (target === "page" && PAGE_READS.has(method)))) {
      return null;
    }
  }
  if (pending) unchecked.push(pending);
  return { unchecked, navigates, acts };
}

module.exports = { call, directTestFlow, imported, member };
