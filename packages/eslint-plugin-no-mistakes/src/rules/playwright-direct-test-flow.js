"use strict";

const { traverse } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { assertion, call, member, subject } = require("./playwright-direct-subject");
const { assertionKind, imported } = require("./playwright-registration");

const ACTIONS = new Set([
  "check",
  "clear",
  "click",
  "dblclick",
  "dragAndDrop",
  "dragTo",
  "fill",
  "hover",
  "press",
  "pressSequentially",
  "selectOption",
  "setChecked",
  "setInputFiles",
  "tap",
  "type",
  "uncheck",
]);
const PAGE_READS = new Set(["title", "screenshot"]);
// `hover` and `setChecked` without `await` do not hide what the rest of the test does.
const NON_ACTIONS = new Set(["hover", "setChecked", "waitForLoadState", "waitForURL"]);
const KEYBOARD_ACTIONS = new Set(["down", "up", "press", "type", "insertText"]);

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

// The callback of `await expect(callback).toPass()`, which runs until its own
// assertions pass. Undefined for any other call.
function retriedCallback({ expression, callee }, page, context) {
  const expect = call(callee.object);
  if (callee.property.name !== "toPass" || !expect || expression.optional) return undefined;
  return assertionKind(expect, page, context) ? (expect.arguments[0] ?? null) : undefined;
}

// Adds the statements to `flow`. False when one of them hides what the test does.
function scanStatements(statements, page, context, flow) {
  return statements.every((statement) => {
    if (statement.type !== "ExpressionStatement") return false;
    const awaited = statement.expression.type === "AwaitExpression";
    const expression = awaited ? statement.expression.argument : statement.expression;
    return scanCall(expression, awaited, page, context, flow);
  });
}

// `expect(await page.getByRole("row").count()).toBe(3)` compares a value that can come from
// the page. `expect(locator)` without `await` compares nothing.
function comparesValue(callee, page, context) {
  const object = member(callee.object);
  const expect = call(object?.property.name === "not" ? object.object : callee.object);
  const value = expect.arguments[0];
  let reads = false;
  if (!subject(value, page, context))
    traverse(context, value, ({ type }) => {
      if (type === "AwaitExpression" || type === "CallExpression") reads = true;
    });
  return reads;
}

function scanRetried(callback, page, context, flow) {
  if (!["FunctionExpression", "ArrowFunctionExpression"].includes(callback?.type)) return false;
  const { body } = callback;
  const inside = { ...flow, retried: true };
  const known =
    body.type === "BlockStatement"
      ? scanStatements(body.body, page, context, inside)
      : // `toPass` awaits the promise that an expression body returns.
        scanCall(
          body.type === "AwaitExpression" ? body.argument : body,
          true,
          page,
          context,
          inside,
        );
  Object.assign(flow, inside, { retried: flow.retried });
  return known;
}

function scanCall(node, awaited, page, context, flow) {
  const direct = directCall(node, page, context);
  if (!direct) return false;
  const { expression, callee } = direct;
  const retried = awaited ? retriedCallback(direct, page, context) : undefined;
  if (retried !== undefined) return scanRetried(retried, page, context, flow);
  const checked = assertion(callee, page, context);
  if (checked !== null) {
    // A retried block runs until a plain comparison holds too.
    if ((checked && awaited) || (flow.retried && comparesValue(callee, page, context)))
      flow.pending = undefined;
    return true;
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
      return false;
    flow.acts = true;
    return true;
  }
  if (target === "page" && method === "goto" && awaited) {
    if (flow.pending) flow.unchecked.push(flow.pending);
    flow.pending = expression;
    flow.navigates = true;
    return true;
  }
  if (target === "page" && method === "waitForURL" && awaited) {
    flow.pending = undefined;
    return true;
  }
  if (target !== "frame" && ACTIONS.has(method) && awaited) {
    // Unreadable options can hide a trial run, so the call counts as an action.
    flow.acts ||= trial(expression.arguments.at(-1)) !== true;
    return true;
  }
  return NON_ACTIONS.has(method) || (target === "page" && PAGE_READS.has(method));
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

  const flow = { unchecked: [], pending: undefined, navigates: false, acts: false };
  if (!scanStatements(callback.body.body, page, context, flow)) return null;
  if (flow.pending) flow.unchecked.push(flow.pending);
  return flow;
}

module.exports = { call, directTestFlow, imported, member };
