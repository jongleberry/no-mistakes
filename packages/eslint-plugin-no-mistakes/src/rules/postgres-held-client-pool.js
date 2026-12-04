"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { calleeName, classify, writtenBesides } = require("./postgres-held-client-classify");

function paramId(param) {
  if (param?.type === "TSParameterProperty") return paramId(param.parameter);
  if (param?.type === "Identifier") return param;
  if (param?.type === "AssignmentPattern" && param.left?.type === "Identifier") return param.left;
  return null;
}

function parameterIndex(fn, node, context) {
  if (!fn || node?.type !== "Identifier") return -1;
  const variable = resolveVariable(node, context);
  if (!variable) return -1;
  for (let index = 0; index < (fn.params?.length ?? 0); index += 1) {
    const id = paramId(fn.params[index]);
    if (id && resolveVariable(id, context) === variable) return index;
  }
  return -1;
}

function receiverEffect(node, owner, context, env) {
  const expression = unwrapExpression(node);
  if (!expression) return { type: "unknown" };
  if (owner && expression.type === "Identifier") {
    const index = parameterIndex(owner, expression, context);
    if (index >= 0) return { type: "param", index };
  }
  const kind = classify(expression, context, env, new Set());
  if (kind.kind === "pool") return { type: "pool", key: kind.key ?? kind.variable };
  if (kind.kind === "unknown") return { type: "unknown" };
  return null;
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
  if (stack.has(fn)) return [];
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
      if (method !== "query" && method !== "connect") return;
      const effect = receiverEffect(callee.object, fn, context, env);
      if (effect) effects.push(effect);
      return;
    }
    if (callee?.type !== "Identifier") return;
    const kind = classify(callee, context, env, new Set());
    if (kind.kind !== "local-function" || kind.fn === fn) return;
    for (const effect of effectsOf(kind.fn, context, env, stack)) {
      const mapped = effect.type === "param" ? argumentEffect(node.arguments, effect.index, fn, context, env) : effect;
      if (mapped) effects.push(mapped);
    }
  };
  walk(fn.body);
  stack.delete(fn);
  env.effects.set(fn, effects);
  return effects;
}

function matchHeld(held, effect) {
  if (!effect || held.size === 0) return null;
  if (effect.type === "pool" && effect.key != null) {
    for (const info of held.values()) {
      if (!info.unknownPool && info.poolKey === effect.key) {
        return { certainty: "definite", client: info.name };
      }
    }
    for (const info of held.values()) {
      if (info.unknownPool) return { certainty: "unknown", client: info.name };
    }
    return null;
  }
  if (effect.type !== "unknown") return null;
  const info = held.values().next().value;
  return info ? { certainty: "unknown", client: info.name } : null;
}

function strongest(effects, held) {
  let unknown = null;
  for (const effect of effects) {
    const hit = matchHeld(held, effect);
    if (hit?.certainty === "definite") return hit;
    if (hit?.certainty === "unknown") unknown = hit;
  }
  return unknown;
}

function memberCheckout(member, context, env) {
  if (member?.type !== "MemberExpression") return null;
  const method = memberPropertyName(member);
  if (method === "query" || method === "connect") {
    return receiverEffect(member.object, null, context, env);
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

function identifierCheckout(id, context, env) {
  if (id?.type !== "Identifier") return null;
  const variable = resolveVariable(id, context);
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
  if (definition.node?.id?.type !== "Identifier") return destructureCheckout(definition, context, env);
  const init = unwrapExpression(definition.node.init);
  if (init?.type === "MemberExpression") return memberCheckout(init, context, env);
  return null;
}

function localFunction(callee, context, env) {
  if (callee?.type !== "Identifier") return null;
  const kind = classify(callee, context, env, new Set());
  return kind.kind === "local-function" ? kind.fn : null;
}

function judgeCheckout(call, held, context, env) {
  const name = calleeName(call.callee);
  if (!name || !env.checkoutHelpers.has(name) || localFunction(unwrapExpression(call.callee), context, env)) {
    return null;
  }
  const effects = [];
  for (const arg of call.arguments ?? []) {
    if (!arg || arg.type === "SpreadElement") {
      effects.push({ type: "unknown" });
      continue;
    }
    const effect = receiverEffect(arg, null, context, env);
    if (effect) effects.push(effect);
  }
  return (
    strongest(effects, held) ?? {
      certainty: "unknown",
      client: held.values().next().value?.name ?? "client",
    }
  );
}

function judgePoolCall(call, held, context, env, report) {
  if (!call || held.size === 0) return;
  const callee = unwrapExpression(call.callee);
  if (!callee) return;
  if (callee.type === "MemberExpression") {
    const method = memberPropertyName(callee);
    if (method === "query" || method === "connect" || !method) {
      const hit = matchHeld(held, memberCheckout(callee, context, env));
      if (hit) report(call, hit);
      return;
    }
  }
  const extracted = identifierCheckout(callee, context, env);
  if (extracted) {
    const hit = matchHeld(held, extracted);
    if (hit) report(call, hit);
    return;
  }
  const fn = localFunction(callee, context, env);
  if (fn) {
    const effects = effectsOf(fn, context, env).map((effect) =>
      effect.type === "param" ? argumentEffect(call.arguments, effect.index, null, context, env) : effect,
    );
    const hit = strongest(effects.filter(Boolean), held);
    if (hit) report(call, hit);
    return;
  }
  const checkout = judgeCheckout(call, held, context, env);
  if (checkout) report(call, checkout);
}

module.exports = { effectsOf, judgePoolCall, receiverEffect };
