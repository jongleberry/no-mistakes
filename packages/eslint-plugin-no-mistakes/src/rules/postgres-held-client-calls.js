"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { globalFetch } = require("./postgres-held-client-bindings");

function currentClassify(node, context, env, seen) {
  return require("./postgres-held-client-classify").classify(node, context, env, seen);
}

function calleeName(node) {
  const callee = unwrapExpression(node);
  if (callee?.type === "Identifier") return callee.name;
  if (callee?.type === "MemberExpression") return memberPropertyName(callee);
  return null;
}

function returnsPool(fn, context, env) {
  if (!isFunction(fn) || env.functionStack.has(fn)) return false;
  env.functionStack.add(fn);
  try {
    if (fn.body && fn.body.type !== "BlockStatement") {
      return currentClassify(fn.body, context, env, new Set()).kind === "pool";
    }
    let found = false;
    const keys = context.sourceCode?.visitorKeys ?? {};
    const walk = (node) => {
      if (!node || found || (isFunction(node) && node !== fn)) return;
      if (node.type === "ReturnStatement" && node.argument) {
        if (currentClassify(node.argument, context, env, new Set()).kind === "pool") found = true;
      }
      for (const key of keys[node.type] ?? []) {
        const value = node[key];
        if (Array.isArray(value)) value.forEach(walk);
        else if (value?.type) walk(value);
      }
    };
    walk(fn.body);
    return found;
  } finally {
    env.functionStack.delete(fn);
  }
}

function classifyCall(node, context, env, seen) {
  const callee = unwrapExpression(node.callee);
  if (!callee) return { kind: "unknown", reason: "call" };
  if (callee.type === "MemberExpression" && memberPropertyName(callee) === "connect") {
    const receiver = currentClassify(callee.object, context, env, seen);
    if (receiver.kind === "pool") return { kind: "postgres-client" };
    if (receiver.kind === "unknown") return { kind: "unknown", reason: "connect" };
    if (receiver.kind === "external") {
      return { kind: "external", module: receiver.module, name: "connect" };
    }
    return { kind: "other" };
  }
  const name = calleeName(callee);
  if (name && env.poolFactories.has(name)) return { kind: "pool", key: node, variable: null, name };
  if (callee.type === "Identifier" && globalFetch(callee, context)) {
    return { kind: "external", module: null, name: "fetch" };
  }
  if (callee.type === "Identifier") {
    const target = currentClassify(callee, context, env, seen);
    if (target.kind === "local-function") {
      return returnsPool(target.fn, context, env)
        ? { kind: "pool", key: node, variable: null }
        : { kind: "unknown", reason: "local-call" };
    }
    if (target.kind === "foreign" || target.kind === "external") return target;
    if (
      target.kind === "other" ||
      target.kind === "postgres" ||
      target.kind === "postgres-constructor" ||
      target.kind === "postgres-client" ||
      target.kind === "held-client"
    ) {
      return { kind: "other" };
    }
    return { kind: "unknown", reason: "call" };
  }
  if (callee.type === "MemberExpression") {
    const object = currentClassify(callee.object, context, env, seen);
    if (object.kind === "foreign") return { kind: "foreign" };
    if (object.kind === "external") {
      return { kind: "external", module: object.module, name: memberPropertyName(callee) };
    }
    if (object.kind === "unknown") return { kind: "unknown", reason: "member-call" };
    return { kind: "other" };
  }
  return { kind: "unknown", reason: "call" };
}

function classifyMember(node, context, env, seen) {
  if (!memberPropertyName(node)) return { kind: "unknown", reason: "computed" };
  const object = currentClassify(node.object, context, env, seen);
  if (object.kind === "external") {
    return { kind: "external", module: object.module, name: memberPropertyName(node) };
  }
  if (object.kind === "foreign") return { kind: "foreign" };
  if (object.kind === "unknown") return { kind: "unknown", reason: "member" };
  if (
    memberPropertyName(node) === "Pool" &&
    (object.kind === "postgres" || object.kind === "postgres-constructor")
  ) {
    return { kind: "postgres-constructor", name: "Pool" };
  }
  return { kind: "other" };
}

module.exports = { calleeName, classifyCall, classifyMember, returnsPool };
