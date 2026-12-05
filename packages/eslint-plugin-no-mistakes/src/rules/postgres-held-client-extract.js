"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { classify, writtenBesides } = require("./postgres-held-client-classify");

function receiverEffect(node, owner, context, env) {
  return require("./postgres-held-client-pool").receiverEffect(node, owner, context, env);
}

function memberCheckout(member, context, env) {
  if (member?.type !== "MemberExpression") return null;
  const method = memberPropertyName(member);
  if (method === "query" || method === "connect") {
    const effect = receiverEffect(member.object, null, context, env);
    return effect ? { ...effect, method } : null;
  }
  if (method) return null;
  const effect = receiverEffect(member.object, null, context, env);
  if (effect?.type === "pool" || effect?.type === "unknown") return { type: "unknown" };
  return null;
}

function staticPropertyName(property) {
  if (!property || property.type !== "Property" || property.computed) return null;
  if (property.key?.type === "Identifier") return property.key.name;
  if (property.key?.type === "Literal" && typeof property.key.value === "string") {
    return property.key.value;
  }
  return null;
}

function patternHit(pattern, target) {
  if (!pattern || !target) return null;
  if (pattern.type === "Identifier") return pattern === target ? { kind: "id" } : null;
  if (pattern.type === "AssignmentPattern") return patternHit(pattern.left, target);
  if (pattern.type === "ObjectPattern") {
    for (const property of pattern.properties ?? []) {
      if (!property) continue;
      if (property.type === "RestElement") {
        if (patternHit(property.argument, target)) return { kind: "opaque" };
        continue;
      }
      if (property.type !== "Property") continue;
      const hit = patternHit(property.value, target);
      if (!hit) continue;
      if (hit.kind !== "id") return { kind: "opaque" };
      return property.computed
        ? { kind: "dynamic" }
        : { kind: "member", method: staticPropertyName(property) };
    }
    return null;
  }
  if (pattern.type === "ArrayPattern") {
    for (const element of pattern.elements ?? []) {
      if (element && patternHit(element, target)) return { kind: "opaque" };
    }
  }
  return null;
}

function destructureCheckout(definition, context, env) {
  const hit = patternHit(definition.node?.id, definition.name);
  if (!hit) return { type: "unknown" };
  if (hit.kind !== "member") return { type: "unknown" };
  const init = unwrapExpression(definition.node.init);
  if (!init) return { type: "unknown" };
  if (hit.method === "query" || hit.method === "connect") {
    return receiverEffect(init, null, context, env);
  }
  if (!hit.method) {
    const effect = receiverEffect(init, null, context, env);
    if (effect?.type === "pool" || effect?.type === "unknown") return { type: "unknown" };
  }
  return null;
}

function identifierCheckout(id, context, env, seen = new Set()) {
  if (id?.type !== "Identifier") return null;
  const variable = resolveVariable(id, context);
  if (variable && seen.has(variable)) return { type: "unknown" };
  if (variable) seen.add(variable);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (!definition || definition.type !== "Variable") {
    return variable && variable.defs.length !== 1 ? { type: "unknown" } : null;
  }
  if (writtenBesides(variable, id)) {
    const init = unwrapExpression(definition.node?.init);
    if (init?.type === "MemberExpression" || definition.node?.id?.type !== "Identifier") {
      return { type: "unknown" };
    }
    return null;
  }
  if (definition.node?.id?.type !== "Identifier")
    return destructureCheckout(definition, context, env);
  const init = unwrapExpression(definition.node.init);
  if (init?.type === "MemberExpression") return memberCheckout(init, context, env);
  if (init?.type === "Identifier") return identifierCheckout(init, context, env, seen);
  return null;
}

function boundClient(id, checkout, context) {
  const info = {
    name: id?.type === "Identifier" ? id.name : "client",
    poolKey: checkout.poolKey,
    unknownPool: checkout.unknownPool,
  };
  if (id?.type === "Identifier") {
    const variable = resolveVariable(id, context);
    return variable ? { key: variable, info } : null;
  }
  if (id?.type !== "ObjectPattern") return null;
  for (const property of id.properties ?? []) {
    if (staticPropertyName(property) !== "release") continue;
    let value = property.value;
    if (value?.type === "AssignmentPattern") value = value.left;
    if (value?.type === "Identifier") info.releaseVariable = resolveVariable(value, context);
  }
  return { key: id, info };
}

function argumentEffect(args, index, owner, context, env) {
  if (!Array.isArray(args) || index < 0 || index >= args.length) return { type: "unknown" };
  for (let position = 0; position <= index; position += 1) {
    if (!args[position] || args[position].type === "SpreadElement") return { type: "unknown" };
  }
  return receiverEffect(args[index], owner, context, env);
}

function effectsOf(fn, context, env, stack = new Set()) {
  if (!isFunction(fn)) return [];
  if (env.effects.has(fn)) return env.effects.get(fn);
  if (stack.has(fn)) {
    env.incomplete ??= new Set();
    for (const frame of stack) env.incomplete.add(frame);
    return [];
  }
  stack.add(fn);
  const effects = [];
  const keys = context.sourceCode?.visitorKeys ?? {};
  const walk = (node) => {
    if (!node?.type || (isFunction(node) && node !== fn)) return;
    if (node.type === "CallExpression") collect(node);
    for (const key of keys[node.type] ?? []) {
      const value = node[key];
      if (Array.isArray(value)) value.forEach(walk);
      else if (value?.type) walk(value);
    }
  };
  const collect = (node) => {
    const callee = unwrapExpression(node.callee);
    if (callee?.type === "MemberExpression") {
      const method = memberPropertyName(callee);
      const effect = receiverEffect(callee.object, fn, context, env);
      if (method !== "query" && method !== "connect") {
        if (method == null && (effect?.type === "pool" || effect?.type === "unknown")) {
          effects.push({ type: "unknown" });
        }
        return;
      }
      if (effect) effects.push({ ...effect, method });
      return;
    }
    if (callee?.type !== "Identifier") return;
    const extracted = identifierCheckout(callee, context, env);
    if (extracted) {
      effects.push(extracted);
      return;
    }
    const kind = classify(callee, context, env, new Set());
    if (kind.kind === "local-function" && kind.fn !== fn) {
      for (const effect of effectsOf(kind.fn, context, env, stack)) {
        const mapped =
          effect.type === "param"
            ? argumentEffect(node.arguments, effect.index, fn, context, env)
            : effect;
        if (mapped) effects.push(mapped);
      }
      return;
    }
    if (!env.checkoutHelpers.has(callee.name)) return;
    for (const arg of node.arguments ?? []) {
      const effect =
        !arg || arg.type === "SpreadElement"
          ? { type: "unknown" }
          : receiverEffect(arg, fn, context, env);
      if (effect) effects.push(effect);
    }
  };
  walk(fn.body);
  stack.delete(fn);
  if (env.incomplete?.delete(fn)) return effects;
  env.effects.set(fn, effects);
  return effects;
}

module.exports = {
  argumentEffect,
  boundClient,
  effectsOf,
  identifierCheckout,
  memberCheckout,
};
