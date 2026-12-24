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
const BRANCHES =
  /^(?:If|Switch|For|ForIn|ForOf|While|DoWhile)Statement$|^(?:Conditional|Logical)Expression$/;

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

// A function of this file that always runs its parameter at once, such as
// `async (run) => { const rows = await run(); return rows; }`. A branch or
// another await can hold the parameter back until there is room.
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
  let straight = true;
  traverse(
    context,
    fn.body,
    (node) => {
      if (
        BRANCHES.test(node.type) ||
        (node.type === "AwaitExpression" && !calls.includes(unwrapExpression(node.argument)))
      )
        straight = false;
    },
    fn,
  );
  return straight;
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
