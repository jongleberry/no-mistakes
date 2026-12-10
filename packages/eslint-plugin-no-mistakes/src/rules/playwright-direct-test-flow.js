"use strict";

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
]);
const SHARED_MATCHERS = new Set(["toHaveScreenshot", "toMatchAriaSnapshot"]);
const PAGE_MATCHERS = new Set(["toHaveTitle", "toHaveURL"]);
const NON_ACTIONS = new Set(["hover", "setChecked", "waitForLoadState", "waitForURL"]);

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

function subject(node, page, context) {
  if (node?.type === "Identifier" && resolveVariable(node, context) === page) return "page";
  const callee = member(call(node)?.callee);
  if (!callee) return null;
  const receiver = subject(callee.object, page, context);
  if (!receiver) return null;
  const method = callee.property.name;
  if (method === "frameLocator" || (method === "contentFrame" && receiver === "locator")) {
    return "frame";
  }
  if (LOCATORS.has(method)) return "locator";
  if (receiver === "frame" && method === "owner") return "locator";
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
    const expression = call(awaited ? statement.expression.argument : statement.expression);
    const callee = member(expression?.callee);
    if (!callee) return null;
    const checked = assertion(callee, page, context);
    if (checked !== null) {
      if (checked && awaited) pending = undefined;
      continue;
    }
    const target = subject(callee.object, page, context);
    const method = callee.property.name;
    if (!target) return null;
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
    } else if (!(NON_ACTIONS.has(method) || (target === "page" && method === "title"))) {
      return null;
    }
  }
  if (pending) unchecked.push(pending);
  return { unchecked, navigates, acts };
}

function enclosingPlaywrightSuites(node, context) {
  const ancestors = context.sourceCode.getAncestors(node);
  return ancestors.filter((ancestor) => {
    const registration = call(ancestor);
    const callee = member(registration?.callee);
    if (!callee || !ancestors.includes(registration.arguments.at(-1))) return false;
    let describe = callee;
    while (describe && ["only", "serial", "parallel"].includes(describe.property.name)) {
      describe = member(describe.object);
    }
    return describe?.property.name === "describe" && imported(describe.object, "test", context);
  });
}

function hasApplicableSetup(suites, context) {
  const program = context.sourceCode.ast;
  const bodies = [program.body, ...suites.map((suite) => suite.arguments.at(-1).body.body)];
  return bodies.some((body) =>
    body?.some((statement) => {
      const registration = statement.type === "ExpressionStatement" && call(statement.expression);
      const callee = member(registration?.callee);
      return (
        callee &&
        ["beforeAll", "beforeEach"].includes(callee.property.name) &&
        imported(callee.object, "test", context)
      );
    }),
  );
}

module.exports = { directTestFlow, enclosingPlaywrightSuites, hasApplicableSetup };
