"use strict";

const { isFunction, unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { resolveRuntimeVariable } = require("./async-target-bindings");
const { memberPropertyName } = require("./postgres-executor");
const { constInitializer, stableFunction } = require("./postgres-no-executor-adapter-binding");
const { staticKeyName } = require("./postgres-no-async-sql-builder-types");
const { moduleNamespace, resolveModuleBinding } = require("./postgres-module-binding");
const { resolveVariable } = require("./postgres-query-text");
const { isPromiseAllCallee } = require("./postgres-runtime-helpers");

function transactionCallback(fn, context, options) {
  const callback = unwrapTransparentParent(fn);
  const call = callback.parent;
  if (call?.type !== "CallExpression" || call.arguments.at(-1) !== callback) return false;
  const callee = unwrapExpression(call.callee);
  if (callee.type === "MemberExpression") {
    return (
      options.transactionCallbackNames.includes(memberPropertyName(callee)) &&
      moduleNamespace(callee.object, context, options) === true
    );
  }
  const binding = resolveModuleBinding(callee, context);
  return (
    binding?.status === "resolved" &&
    binding.source === options.importSpecifier &&
    options.transactionCallbackNames.includes(binding.name)
  );
}

function immutableParameter(id, context) {
  if (id?.type !== "Identifier") return null;
  const variable = resolveVariable(id, context);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (definition?.type !== "Parameter" || variable.references.some((ref) => ref.isWrite())) {
    return null;
  }
  return { definition, variable };
}

function queryProperty(pattern) {
  if (pattern?.type !== "ObjectPattern" && pattern?.type !== "ObjectExpression") return null;
  if (
    pattern.properties.some(
      (property) => property.type !== "Property" || staticKeyName(property) === null,
    )
  )
    return null;
  const matches = pattern.properties.filter((property) => staticKeyName(property) === "query");
  return matches.length === 1 && matches[0].kind === "init" && !matches[0].method
    ? matches[0].value
    : null;
}

function parameterSource(expression, context) {
  const value = unwrapExpression(expression);
  if (value?.type === "Identifier") {
    const param = immutableParameter(value, context);
    if (!param) return null;
    const { definition } = param;
    const index = definition.node.params.findIndex(
      (pattern) => queryProperty(pattern) === definition.name,
    );
    return index >= 0 ? { fn: definition.node, index } : null;
  }
  if (memberPropertyName(value) !== "query") return null;
  const receiver = unwrapExpression(value.object);
  const param = immutableParameter(receiver, context);
  if (!param) return null;
  const { definition, variable } = param;
  if (
    !variable.references.every(({ identifier }) => {
      const member = identifier.parent;
      const consumer = member?.parent;
      return (
        member?.object === identifier &&
        memberPropertyName(member) === "query" &&
        ((consumer?.type === "CallExpression" && consumer.callee === member) ||
          (consumer?.type === "Property" && queryProperty(consumer.parent) === member))
      );
    })
  )
    return null;
  const index = definition.node.params.indexOf(definition.name);
  return index >= 0 ? { fn: definition.node, index } : null;
}

function functionTarget(expression, context, seen = new Set()) {
  const value = unwrapExpression(expression);
  if (isFunction(value)) return value;
  if (value?.type !== "Identifier") return null;
  const fn = stableFunction(value, context);
  if (fn) return fn;
  const initializer = constInitializer(value, context, seen);
  return initializer ? functionTarget(initializer, context, seen) : null;
}

function functionCall(fn) {
  let body = unwrapExpression(fn.body);
  if (body.type === "BlockStatement") {
    if (body.body.length !== 1) return null;
    const [statement] = body.body;
    if (statement.type === "ReturnStatement") body = unwrapExpression(statement.argument);
    else if (
      statement.type === "ExpressionStatement" &&
      statement.expression.type === "AwaitExpression"
    ) {
      body = statement.expression;
    } else {
      return null;
    }
  }
  if (body?.type === "AwaitExpression") body = unwrapExpression(body.argument);
  return body?.type === "CallExpression" ? body : null;
}

function transactionOwner(argument, context, options) {
  const call = unwrapExpression(argument);
  if (call?.type !== "CallExpression" || call.optional) return null;
  const direct = parameterSource(call.callee, context);
  if (direct?.index === 0 && transactionCallback(direct.fn, context, options)) return direct.fn;

  const helper = functionTarget(call.callee, context);
  if (!helper || call.arguments.some((item) => item.type === "SpreadElement")) return null;
  const inner = functionCall(helper);
  const forwarded = parameterSource(inner?.callee, context);
  if (forwarded?.fn !== helper) return null;
  const actual = queryProperty(unwrapExpression(call.arguments[forwarded.index]));
  const source = parameterSource(actual, context);
  return source?.index === 0 && transactionCallback(source.fn, context, options) ? source.fn : null;
}

function containsConcurrentTransactionQueries(call, context, options) {
  if (
    options.transactionCallbackNames.length === 0 ||
    !isPromiseAllCallee(call.callee) ||
    resolveRuntimeVariable(unwrapExpression(unwrapExpression(call.callee).object), context)
  ) {
    return false;
  }
  const items = unwrapExpression(call.arguments[0]);
  if (items?.type !== "ArrayExpression") return false;
  const sessions = new Set();
  for (const argument of items.elements) {
    const session = transactionOwner(argument, context, options);
    if (!session) continue;
    if (sessions.has(session)) return true;
    sessions.add(session);
  }
  return false;
}

module.exports = { containsConcurrentTransactionQueries };
