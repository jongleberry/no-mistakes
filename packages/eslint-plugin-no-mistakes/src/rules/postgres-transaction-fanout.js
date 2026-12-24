"use strict";

const { isFunction, unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { resolveRuntimeVariable } = require("./async-target-bindings");
const { memberPropertyName } = require("./postgres-executor");
const { constInitializer, stableFunction } = require("./postgres-no-executor-adapter-binding");
const { staticKeyName } = require("./postgres-no-async-sql-builder-types");
const { resolveVariable } = require("./postgres-query-text");
const { isPromiseAllCallee } = require("./postgres-runtime-helpers");
const { transactionCallback } = require("./postgres-transaction-wrapper");

function immutableParameter(id, context) {
  if (id?.type !== "Identifier") return null;
  const variable = resolveVariable(id, context);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (
    definition?.type !== "Parameter" ||
    variable.references.some((ref) => ref.isWrite() && !ref.init)
  ) {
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

function parameterPattern(parameter) {
  return parameter.type === "AssignmentPattern" ? parameter.left : parameter;
}

function isUnsafeMemberUsage(usage) {
  const parent = usage.parent;
  if (
    (parent.type === "CallExpression" || parent.type === "NewExpression") &&
    parent.callee === usage
  ) {
    return true;
  }
  if (parent.type === "TaggedTemplateExpression" && parent.tag === usage) return true;
  if (
    (parent.type === "AssignmentExpression" ||
      parent.type === "AssignmentPattern" ||
      parent.type === "ForInStatement" ||
      parent.type === "ForOfStatement") &&
    parent.left === usage
  ) {
    return true;
  }
  return (
    parent.type === "UpdateExpression" ||
    parent.type === "ArrayPattern" ||
    parent.type === "RestElement" ||
    (parent.type === "UnaryExpression" && parent.operator === "delete") ||
    (parent.type === "Property" && parent.parent.type === "ObjectPattern" && parent.value === usage)
  );
}

function isSafeSessionReference(identifier) {
  const receiverReference = unwrapTransparentParent(identifier);
  const member = receiverReference.parent;
  if (member?.type !== "MemberExpression" || member.object !== receiverReference) return false;
  const usage = unwrapTransparentParent(member);
  const consumer = usage.parent;
  if (memberPropertyName(member) === "query") {
    return (
      (consumer?.type === "CallExpression" && unwrapExpression(consumer.callee) === member) ||
      (consumer?.type === "Property" &&
        consumer.parent.type === "ObjectExpression" &&
        unwrapExpression(queryProperty(consumer.parent)) === member)
    );
  }
  return !member.computed && !isUnsafeMemberUsage(usage);
}

function parameterSource(expression, context) {
  const value = unwrapExpression(expression);
  if (value?.type === "Identifier") {
    const param = immutableParameter(value, context);
    if (!param) return null;
    const { definition } = param;
    const index = definition.node.params.findIndex(
      (pattern) => queryProperty(parameterPattern(pattern)) === definition.name,
    );
    return index >= 0 ? { fn: definition.node, index } : null;
  }
  if (memberPropertyName(value) !== "query") return null;
  const receiver = unwrapExpression(value.object);
  const param = immutableParameter(receiver, context);
  if (!param) return null;
  const { definition, variable } = param;
  if (
    !variable.references.every(({ identifier, init }) => init || isSafeSessionReference(identifier))
  ) {
    return null;
  }
  const index = definition.node.params.findIndex(
    (pattern) => parameterPattern(pattern) === definition.name,
  );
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

function transactionOwner(argument, context) {
  const call = unwrapExpression(argument);
  if (call?.type !== "CallExpression" || call.optional) return null;
  const direct = parameterSource(call.callee, context);
  if (direct?.index === 0) return direct.fn;

  const helper = functionTarget(call.callee, context);
  if (!helper || call.arguments.some((item) => item.type === "SpreadElement")) return null;
  const inner = functionCall(helper);
  const forwarded = parameterSource(inner?.callee, context);
  if (forwarded?.fn !== helper) return null;
  const actual = queryProperty(unwrapExpression(call.arguments[forwarded.index]));
  const source = parameterSource(actual, context);
  return source?.index === 0 ? source.fn : null;
}

function containsConcurrentTransactionQueries(call, context, options) {
  if (
    !options.importSpecifier ||
    options.transactionCallbackNames.length === 0 ||
    !isPromiseAllCallee(call.callee) ||
    resolveRuntimeVariable(unwrapExpression(unwrapExpression(call.callee).object), context)
  ) {
    return false;
  }
  const items = unwrapExpression(call.arguments[0]);
  if (items?.type !== "ArrayExpression") return false;
  const sessions = new Set();
  let unresolved = false;
  for (const argument of items.elements) {
    const session = transactionOwner(argument, context);
    if (!session) continue;
    if (!sessions.has(session)) {
      sessions.add(session);
      continue;
    }
    const status = transactionCallback(session, context, options);
    if (status === true) return true;
    if (status === "unresolved") unresolved = true;
  }
  return unresolved ? "unresolved" : false;
}

module.exports = { containsConcurrentTransactionQueries, functionTarget };
