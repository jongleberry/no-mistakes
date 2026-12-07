"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { globalFetch, unboundGlobal, writtenBesides } = require("./postgres-held-client-bindings");
const { localObjectProperty } = require("./postgres-held-client-calls");
const { classify } = require("./postgres-held-client-classify");
const { parameterIndex } = require("./postgres-held-client-pool");

const POSTGRES = new Set([
  "held-client",
  "pool",
  "postgres",
  "postgres-client",
  "postgres-constructor",
]);
const CHECKOUT = new Set(["connect", "query"]);

function definite(name) {
  return { certainty: "definite", name: name || "call" };
}

function unknown(name) {
  return { certainty: "unknown", name: name || "call" };
}

function implicitGlobal(node, context) {
  if (node?.type !== "Identifier" || globalFetch(node, context)) return false;
  const variable = resolveVariable(node, context);
  return (
    !variable || variable.defs.every((definition) => definition.type === "ImplicitGlobalVariable")
  );
}

function valueKind(node, context, env) {
  const expression = unwrapExpression(node);
  if (!expression) return { kind: "unknown", reason: "empty" };
  if (implicitGlobal(expression, context)) return { kind: "other" };
  return classify(expression, context, env, new Set());
}

function label(object, method, kind) {
  const receiver = object?.type === "Identifier" ? object.name : kind.name;
  if (receiver && method) return `${receiver}.${method}`;
  return method || receiver || kind.name || "call";
}

function allowed(call, env, context) {
  if (env.allowReceivers.size === 0) return false;
  const callee = unwrapExpression(call.callee);
  if (callee?.type === "Identifier" && env.allowReceivers.has(callee.name)) return true;
  if (callee?.type !== "MemberExpression") return false;
  const method = memberPropertyName(callee);
  if (method && env.allowReceivers.has(method)) return true;
  const object = unwrapExpression(callee.object);
  if (object?.type !== "Identifier") return false;
  if (env.allowReceivers.has(object.name)) return true;
  if (env.paramExprs && context) {
    const variable = resolveVariable(object, context);
    const arg = variable ? unwrapExpression(env.paramExprs.get(variable)) : null;
    if (arg?.type === "Identifier" && env.allowReceivers.has(arg.name)) return true;
  }
  return false;
}

function localMethodEffect(object, method, context, env) {
  if (!method) return null;
  const prop = localObjectProperty(object, method, context, new Set());
  if (prop?.mutated || prop?.uncertain) return unknown(method);
  if (!prop?.value) return null;
  const value = unwrapExpression(prop.value);
  if (isFunction(value)) return { certainty: "local", fn: value, name: method };
  const propKind = valueKind(value, context, env);
  if (propKind.kind === "local-function") {
    return { certainty: "local", fn: propKind.fn, name: method };
  }
  if (propKind.kind === "external") return definite(propKind.name || method);
  if (propKind.kind === "unknown") return unknown(method);
  return null;
}

function localFunctionEffect(fn, method, name) {
  if (method && name === "apply") return unknown("apply");
  if (method && name === "call") return { certainty: "local", fn, name: "call", offset: 1 };
  if (method) return unknown(name);
  return { certainty: "local", fn };
}

function describeMember(member, owner, context, env, call) {
  const method = memberPropertyName(member);
  const object = unwrapExpression(member.object);
  if (
    (method === "then" || method === "catch" || method === "finally") &&
    object?.type === "CallExpression"
  ) {
    return null;
  }
  if (method === "fetch" && unboundGlobal(object, context, "globalThis")) return definite("fetch");
  if (owner && object?.type === "Identifier") {
    const index = parameterIndex(owner, object, context);
    if (index >= 0 && !writtenBesides(resolveVariable(object, context), object)) {
      return {
        certainty: "param",
        index,
        method: true,
        name: method || object.name,
        call,
        ownerFn: owner,
      };
    }
  }
  const kind = valueKind(member.object, context, env);
  if (POSTGRES.has(kind.kind)) return null;
  if (kind.kind === "unknown" && method && CHECKOUT.has(method)) return null;
  if (kind.kind === "external") return definite(label(object, method, kind));
  if (kind.kind === "local-function" && (method === "call" || method === "apply")) {
    return localFunctionEffect(kind.fn, true, method);
  }
  if (kind.kind === "other") {
    const local = localMethodEffect(member.object, method, context, env);
    if (local) return local;
  }
  if (kind.kind === "unknown") return unknown(method || "call");
  return null;
}

function describeIdentifier(identifier, owner, context, env) {
  if (globalFetch(identifier, context)) return definite("fetch");
  if (owner) {
    const index = parameterIndex(owner, identifier, context);
    if (index >= 0 && !writtenBesides(resolveVariable(identifier, context), identifier)) {
      return { certainty: "param", index, method: false, name: identifier.name };
    }
  }
  const kind = valueKind(identifier, context, env);
  if (kind.kind === "local-function") {
    return { certainty: "local", fn: kind.fn, name: identifier.name };
  }
  if (kind.kind === "external") return definite(kind.name || identifier.name);
  if (kind.kind === "unknown") return unknown(identifier.name);
  return null;
}

function describeCall(call, owner, context, env) {
  const callee = unwrapExpression(call?.callee);
  if (!callee) return unknown("call");
  if (callee.type === "MemberExpression") return describeMember(callee, owner, context, env, call);
  if (callee.type === "Identifier") return describeIdentifier(callee, owner, context, env);
  const kind = valueKind(callee, context, env);
  if (kind.kind === "local-function") return { certainty: "local", fn: kind.fn };
  if (kind.kind === "external") return definite(kind.name || "call");
  if (kind.kind === "unknown") return unknown("call");
  return null;
}

function mapArgument(effect, call, owner, context, env) {
  const args = call.arguments ?? [];
  const checkout = effect.method && CHECKOUT.has(effect.name);
  const unresolved = checkout ? null : unknown(effect.name);
  if (effect.index < 0 || effect.index >= args.length) return unresolved;
  for (let position = 0; position <= effect.index; position += 1) {
    if (!args[position] || args[position].type === "SpreadElement") return unresolved;
  }
  const argument = unwrapExpression(args[effect.index]);
  if (owner && argument?.type === "Identifier") {
    const index = parameterIndex(owner, argument, context);
    if (index >= 0 && !writtenBesides(resolveVariable(argument, context), argument)) {
      return {
        certainty: "param",
        index,
        method: effect.method,
        name: effect.name,
        call: effect.call,
        ownerFn: effect.ownerFn,
      };
    }
  }
  if (argument?.type === "Identifier" && env.allowReceivers.has(argument.name)) return null;
  const kind = valueKind(argument, context, env);
  if (kind.kind === "other" && effect.method) {
    const local = localMethodEffect(argument, effect.name, context, env);
    if (local) return local;
  }
  if (checkout && kind.kind !== "external") return null;
  if (kind.kind === "local-function") {
    return localFunctionEffect(kind.fn, effect.method, effect.name);
  }
  if (kind.kind === "external") {
    if (effect.method && argument?.type === "Identifier") {
      return definite(`${argument.name}.${effect.name}`);
    }
    return definite(argument?.type === "Identifier" ? argument.name : kind.name || effect.name);
  }
  if (kind.kind === "unknown") return unknown(effect.name);
  return null;
}

module.exports = { allowed, describeCall, mapArgument };
