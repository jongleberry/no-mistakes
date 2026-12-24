"use strict";

const {
  findContainingFunction,
  isFunction,
  traverse,
  unwrapExpression,
  unwrapTransparentParent,
} = require("./async-ast");
const { resolveRuntimeVariable } = require("./async-target-bindings");
const { TRANSACTION_IMPORTS, memberPropertyName } = require("./postgres-executor");
const { invokedMethod } = require("./postgres-fanout-calls");
const { ownerBinding } = require("./postgres-fanout-parameters");
const { resolveModuleBinding } = require("./postgres-module-binding");
const { functionTarget } = require("./postgres-transaction-fanout");

// Built-in methods that run a function without a limit, and its last argument position.
const UNLIMITED_METHODS = new Map([
  ["then", 1],
  ...[
    "catch",
    "every",
    "filter",
    "finally",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "map",
    "reduce",
    "reduceRight",
    "some",
  ].map((name) => [name, 0]),
]);
const UNLIMITED_GLOBALS = new Set(["queueMicrotask", "setImmediate", "setTimeout"]);
// Each branch, with the part of it that always runs first.
const BRANCHES = new Map([
  ["ConditionalExpression", "test"],
  ["DoWhileStatement", "body"],
  ["ForInStatement", "right"],
  ["ForOfStatement", "right"],
  ["ForStatement", "init"],
  ["IfStatement", "test"],
  ["LogicalExpression", "left"],
  ["SwitchStatement", "discriminant"],
  ["WhileStatement", "test"],
]);

function calleeName(callee, context) {
  if (callee.type === "MemberExpression") return memberPropertyName(callee);
  return resolveModuleBinding(callee, context)?.name ?? callee.name;
}

function isGlobal(node, context) {
  return node.type === "Identifier" && !resolveRuntimeVariable(node, context);
}

function calledParameter(identifier) {
  const callee = unwrapTransparentParent(identifier);
  const call = callee.parent;
  return call.type === "CallExpression" && call.callee === callee ? call : null;
}

function contains(node, call) {
  return Boolean(node) && node.range[0] <= call.range[0] && call.range[1] <= node.range[1];
}

// Whether a branch or an await can delay `call`. One that starts later, or that only uses
// the result of the call, cannot: the call has already started.
function holdsBack(node, call) {
  if (node.range[0] >= call.range[0]) return false;
  if (node.type === "AwaitExpression") return !contains(node, call);
  return BRANCHES.has(node.type) && !contains(node[BRANCHES.get(node.type)], call);
}

// A function of this file that always runs its parameter at once, such as
// `async (run) => { const rows = await run(); return rows[0] ?? null; }`. A branch or an
// await before the first call can hold the parameter back until there is room.
function runsAtOnce(fn, index, context) {
  if (fn.generator) return false;
  const parameter = fn.params.filter((item) => item.name !== "this")[index];
  if (parameter?.type !== "Identifier") return false;
  const { references } = context.sourceCode
    .getDeclaredVariables(fn)
    .find((variable) => variable.name === parameter.name);
  const calls = references.map(({ identifier }) => calledParameter(identifier));
  if (!calls.length || calls.some((call) => !call || findContainingFunction(call) !== fn))
    return false;
  let held = false;
  traverse(
    context,
    fn.body,
    (node) => {
      held ||= holdsBack(node, calls[0]);
    },
    fn,
  );
  return !held;
}

function runsWithoutLimit(call, argument, context, options) {
  const method = invokedMethod(call, context);
  if (method) {
    const position = method.arguments.indexOf(argument);
    if (position >= 0 && position <= UNLIMITED_METHODS.get(method.name)) return true;
    const receiver = unwrapExpression(method.callee.object);
    if (method.name === "from" && receiver.name === "Array" && isGlobal(receiver, context))
      return true;
  }
  const callee = unwrapExpression(call.callee);
  const name = calleeName(callee, context);
  if (TRANSACTION_IMPORTS.has(name) || options.transactionCallbackNames.includes(name)) return true;
  if (UNLIMITED_GLOBALS.has(name) && isGlobal(callee, context)) return true;
  const before = call.arguments.slice(0, call.arguments.indexOf(argument));
  if (before.some((item) => item.type === "SpreadElement")) return false;
  const target = functionTarget(callee, context);
  return Boolean(target) && runsAtOnce(target, before.length, context);
}

// Every place that receives the function, or null when one of them is not a call argument.
function handedTo(fn, context) {
  const value = unwrapTransparentParent(fn);
  const uses = [value];
  if (value.parent.type !== "CallExpression") {
    const binding = ownerBinding(fn, context);
    if (!binding) return null;
    const references = binding.references.filter((reference) => !reference.init);
    uses.splice(0, 1, ...references.map((item) => unwrapTransparentParent(item.identifier)));
  }
  return uses.every(
    (use) => use.parent.type === "CallExpression" && use.parent.arguments.includes(use),
  )
    ? uses
    : null;
}

// Whether another call decides when this function runs, as in `limit(() => query(sql))`.
function limiterCheck(context, options) {
  return (fn) => {
    if (!isFunction(fn)) return false;
    const uses = handedTo(fn, context);
    return (
      Boolean(uses?.length) &&
      uses.every((use) => !runsWithoutLimit(use.parent, use, context, options))
    );
  };
}

module.exports = { limiterCheck };
