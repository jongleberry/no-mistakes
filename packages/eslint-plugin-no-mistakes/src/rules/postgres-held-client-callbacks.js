"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { calleeName, classify } = require("./postgres-held-client-classify");

function paramId(param) {
  if (param?.type === "TSParameterProperty") return paramId(param.parameter);
  if (param?.type === "Identifier") return param;
  if (param?.type === "AssignmentPattern" && param.left?.type === "Identifier") return param.left;
  return null;
}

function asFunction(node, context, env) {
  const expression = unwrapExpression(node);
  if (isFunction(expression)) return expression;
  if (expression?.type !== "Identifier") return null;
  const kind = classify(expression, context, env, new Set());
  return kind.kind === "local-function" ? kind.fn : null;
}

function issuingPool(args, callbackNode, context, env) {
  let key = null;
  for (const arg of args ?? []) {
    if (!arg || arg === callbackNode || isFunction(unwrapExpression(arg))) continue;
    const kind = classify(arg, context, env, new Set());
    if (kind.kind !== "pool") continue;
    const next = kind.key ?? kind.variable;
    if (key && key !== next) return null;
    key = next;
  }
  return key;
}

function transactionCallback(call, context, env) {
  if (env.transactionHelpers.size === 0) return null;
  const name = calleeName(call.callee);
  if (!name || !env.transactionHelpers.has(name)) return null;
  let argument = null;
  let fn = null;
  for (const arg of call.arguments ?? []) {
    const found = asFunction(arg, context, env);
    if (found) {
      argument = arg;
      fn = found;
    }
  }
  if (!fn) return null;
  const param = paramId(fn.params?.[0]);
  const poolKey = issuingPool(call.arguments, argument, context, env);
  return {
    argument,
    arity: 1,
    fn,
    hold: { poolKey, unknownPool: poolKey == null, name: param?.name ?? "tx" },
    param,
  };
}

function connectCallback(call, context, env) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "connect") return null;
  let argument = null;
  let fn = null;
  for (const arg of call.arguments ?? []) {
    const found = asFunction(arg, context, env);
    if (found) {
      argument = arg;
      fn = found;
    }
  }
  if (!fn) return null;
  const receiver = classify(callee.object, context, env, new Set());
  if (receiver.kind !== "pool" && receiver.kind !== "unknown") return null;
  const client = paramId(fn.params?.[1]);
  const release = paramId(fn.params?.[2]);
  return {
    argument,
    arity: 3,
    fn,
    hold: {
      poolKey: receiver.kind === "pool" ? (receiver.key ?? receiver.variable) : null,
      unknownPool: receiver.kind !== "pool",
      name: client?.name ?? "client",
      releaseName: release,
    },
    param: client,
  };
}

module.exports = {
  asFunction,
  connectCallback,
  issuingPool,
  paramId,
  transactionCallback,
};
