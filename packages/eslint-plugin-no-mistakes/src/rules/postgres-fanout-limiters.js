"use strict";

const { unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { memberPropertyName } = require("./postgres-executor");
const { resolveModuleBinding } = require("./postgres-module-binding");
const { transactionCallback } = require("./postgres-transaction-wrapper");

const PROMISE_METHODS = new Set(["catch", "finally", "then"]);
const ARRAY_METHODS = new Set([
  "every",
  "filter",
  "find",
  "flatMap",
  "forEach",
  "map",
  "reduce",
  "some",
]);

// `ready.then(fn)`, `rows.map(fn)`, and the functions of the configured database module run
// `fn` without a limit. `limiter.map(rows, fn)` takes the function second.
function runsWithoutLimit(call, argument, context, options) {
  const callee = unwrapExpression(call.callee);
  let owner = callee;
  if (callee.type === "MemberExpression") {
    const name = memberPropertyName(callee);
    if (PROMISE_METHODS.has(name)) return true;
    if (ARRAY_METHODS.has(name) && call.arguments[0] === argument) return true;
  }
  while (owner.type === "MemberExpression") owner = unwrapExpression(owner.object);
  if (
    options.importSpecifier &&
    resolveModuleBinding(owner, context)?.source === options.importSpecifier
  )
    return true;
  return Boolean(transactionCallback(argument, context, options));
}

function passedToPossibleLimiter(node, context, options) {
  const argument = unwrapTransparentParent(node);
  const call = argument.parent;
  return (
    call.type === "CallExpression" &&
    call.arguments.includes(argument) &&
    !runsWithoutLimit(call, argument, context, options)
  );
}

// `load` in `const load = () => query(id)` or `function load() { return query(id); }`.
function functionVariable(fn, context) {
  const owner = fn.type === "FunctionDeclaration" ? fn : unwrapTransparentParent(fn).parent;
  if (owner !== fn && (owner.type !== "VariableDeclarator" || owner.id.type !== "Identifier"))
    return null;
  return context.sourceCode.getDeclaredVariables(owner)[0];
}

// True for a function that only another call runs, as in `limit(() => query(id))`. One file
// does not show whether that call is a limiter, so the rule does not judge the function.
function mayBeLimited(fn, context, options) {
  if (passedToPossibleLimiter(fn, context, options)) return true;
  const uses = functionVariable(fn, context)?.references.filter((reference) => !reference.init);
  return Boolean(
    uses?.length &&
    uses.every(({ identifier }) => passedToPossibleLimiter(identifier, context, options)),
  );
}

module.exports = { mayBeLimited };
