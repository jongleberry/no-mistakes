"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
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

function poolFromReturns(found) {
  if (found.length === 0) return null;
  if (found.every((kind) => kind.kind === "param" && kind.index === found[0].index))
    return found[0];
  if (found.every((kind) => kind.kind === "pool" && !kind.variable)) {
    return { kind: "pool", fresh: true };
  }
  const variable = found[0].variable;
  if (
    found.every((kind) => kind.kind === "pool") &&
    variable &&
    found.every((kind) => kind.variable === variable)
  ) {
    return found[0];
  }
  return { kind: "unknown", reason: "local-call" };
}

function returnsPool(fn, context, env) {
  if (!isFunction(fn) || env.functionStack.has(fn)) return null;
  env.functionStack.add(fn);
  try {
    const found = [];
    const consider = (expression) => {
      const value = unwrapExpression(expression);
      if (value?.type === "Identifier") {
        const variable = resolveVariable(value, context);
        const index = variable ? parameterIndex(fn, variable) : -1;
        if (index >= 0) {
          found.push({ kind: "param", index });
          return;
        }
      }
      const kind = currentClassify(expression, context, env, new Set());
      if (kind.kind === "pool") found.push(kind);
    };
    if (fn.body && fn.body.type !== "BlockStatement") {
      consider(fn.body);
    } else {
      const keys = context.sourceCode?.visitorKeys ?? {};
      const walk = (node) => {
        if (!node || (isFunction(node) && node !== fn)) return;
        if (node.type === "ReturnStatement" && node.argument) consider(node.argument);
        for (const key of keys[node.type] ?? []) {
          const value = node[key];
          if (Array.isArray(value)) value.forEach(walk);
          else if (value?.type) walk(value);
        }
      };
      walk(fn.body);
    }
    return poolFromReturns(found);
  } finally {
    env.functionStack.delete(fn);
  }
}

function parameterIndex(fn, variable) {
  const params = fn.params ?? [];
  for (let index = 0; index < params.length; index += 1) {
    let node = params[index];
    if (node?.type === "TSParameterProperty") node = node.parameter;
    if (node?.type === "AssignmentPattern") node = node.left;
    if (
      node?.type === "Identifier" &&
      variable.defs?.some((definition) => definition.name === node || definition.node === node)
    ) {
      return index;
    }
  }
  return -1;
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
      const produced = returnsPool(target.fn, context, env);
      if (!produced) return { kind: "unknown", reason: "local-call" };
      if (produced.kind === "param") {
        const argument = node.arguments?.[produced.index];
        if (!argument || argument.type === "SpreadElement") {
          return { kind: "unknown", reason: "local-call" };
        }
        return currentClassify(argument, context, env, seen);
      }
      if (produced.kind !== "pool" || produced.fresh || !produced.variable) {
        return produced.kind === "pool" ? { kind: "pool", key: node, variable: null } : produced;
      }
      return {
        kind: "pool",
        key: produced.key ?? produced.variable,
        variable: produced.variable,
        name: produced.name,
      };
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
