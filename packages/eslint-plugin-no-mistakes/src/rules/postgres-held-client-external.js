"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { isAwaited } = require("./postgres-held-client-await");
const { globalFetch, unboundGlobal } = require("./postgres-held-client-bindings");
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

function allowed(call, env) {
  if (env.allowReceivers.size === 0) return false;
  const callee = unwrapExpression(call.callee);
  if (callee?.type === "Identifier" && env.allowReceivers.has(callee.name)) return true;
  if (callee?.type !== "MemberExpression") return false;
  const method = memberPropertyName(callee);
  if (method && env.allowReceivers.has(method)) return true;
  const object = unwrapExpression(callee.object);
  return object?.type === "Identifier" && env.allowReceivers.has(object.name);
}

function describeMember(member, owner, context, env) {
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
    if (index >= 0) return { certainty: "param", index, method: true, name: method || object.name };
  }
  const kind = valueKind(member.object, context, env);
  if (POSTGRES.has(kind.kind)) return null;
  if (kind.kind === "unknown" && method && CHECKOUT.has(method)) return null;
  if (kind.kind === "external") return definite(label(object, method, kind));
  if (kind.kind === "unknown") return unknown(method || "call");
  return null;
}

function describeIdentifier(identifier, owner, context, env) {
  if (globalFetch(identifier, context)) return definite("fetch");
  if (owner) {
    const index = parameterIndex(owner, identifier, context);
    if (index >= 0) return { certainty: "param", index, method: false, name: identifier.name };
  }
  const kind = valueKind(identifier, context, env);
  if (kind.kind === "local-function")
    return { certainty: "local", fn: kind.fn, name: identifier.name };
  if (kind.kind === "external") return definite(kind.name || identifier.name);
  if (kind.kind === "unknown") return unknown(identifier.name);
  return null;
}

function describeCall(call, owner, context, env) {
  const callee = unwrapExpression(call?.callee);
  if (!callee) return unknown("call");
  if (callee.type === "MemberExpression") return describeMember(callee, owner, context, env);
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
    if (index >= 0) return { ...effect, index };
  }
  if (argument?.type === "Identifier" && env.allowReceivers.has(argument.name)) return null;
  const kind = valueKind(argument, context, env);
  if (checkout && kind.kind !== "external") return null;
  if (kind.kind === "local-function") return { certainty: "local", fn: kind.fn };
  if (kind.kind === "external") {
    if (effect.method && argument?.type === "Identifier")
      return definite(`${argument.name}.${effect.name}`);
    return definite(argument?.type === "Identifier" ? argument.name : kind.name || effect.name);
  }
  if (kind.kind === "unknown") return unknown(effect.name);
  return null;
}

function awaitedCalls(fn, parents, context) {
  const found = [];
  const keys = context.sourceCode?.visitorKeys ?? {};
  const walk = (node) => {
    if (!node || typeof node.type !== "string") return;
    if (isFunction(node) && node !== fn) return;
    if (node.type === "CallExpression" && isAwaited(node, parents, context)) found.push(node);
    for (const key of keys[node.type] ?? []) {
      const value = node[key];
      if (Array.isArray(value)) value.forEach(walk);
      else walk(value);
    }
  };
  walk(fn.body);
  return found;
}

function functionEffects(fn, parents, context, env, stack) {
  if (!isFunction(fn) || stack.has(fn)) return [];
  stack.add(fn);
  const effects = [];
  try {
    for (const call of awaitedCalls(fn, parents, context)) {
      if (allowed(call, env)) continue;
      const effect = describeCall(call, fn, context, env);
      if (!effect) continue;
      if (effect.certainty !== "local") {
        effects.push(effect);
        continue;
      }
      for (const nested of functionEffects(effect.fn, parents, context, env, stack)) {
        if (nested.certainty === "param") {
          const mapped = mapArgument(nested, call, fn, context, env);
          if (mapped?.certainty === "local") {
            effects.push(...functionEffects(mapped.fn, parents, context, env, stack));
          } else if (mapped) effects.push(mapped);
        } else effects.push(nested);
      }
    }
    return effects;
  } finally {
    stack.delete(fn);
  }
}

function strongest(effects) {
  let fallback = null;
  for (const effect of effects) {
    if (effect?.certainty === "definite") return effect;
    if (effect?.certainty === "unknown") fallback = effect;
  }
  return fallback;
}

function judgeExternalCall(call, held, context, env, parents, report) {
  if (!call || held.size === 0 || !isAwaited(call, parents, context) || allowed(call, env)) return;
  const effect = describeCall(call, null, context, env);
  const hit =
    effect?.certainty === "local"
      ? strongest(
          functionEffects(effect.fn, parents, context, env, new Set()).flatMap((item) => {
            const mapped =
              item.certainty === "param" ? mapArgument(item, call, null, context, env) : item;
            if (mapped?.certainty === "local") {
              return functionEffects(mapped.fn, parents, context, env, new Set());
            }
            return mapped ? [mapped] : [];
          }),
        )
      : effect;
  if (!hit || (hit.certainty !== "definite" && hit.certainty !== "unknown")) return;
  report(call, { ...hit, client: held.values().next().value?.name || "client" });
}

module.exports = { judgeExternalCall };
