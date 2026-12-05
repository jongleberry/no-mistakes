"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { calleeName, classify, writtenBesides } = require("./postgres-held-client-classify");
const {
  argumentEffect,
  effectsOf,
  identifierCheckout,
  memberCheckout,
} = require("./postgres-held-client-extract");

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
    if (index >= 0) {
      if (writtenBesides(resolveVariable(expression, context), expression))
        return { type: "unknown" };
      return { type: "param", index };
    }
  }
  const kind = classify(expression, context, env, new Set());
  if (kind.kind === "pool") return { type: "pool", key: kind.key ?? kind.variable };
  if (kind.kind === "unknown") return { type: "unknown" };
  return null;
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

function localFunction(callee, context, env) {
  if (callee?.type !== "Identifier") return null;
  const kind = classify(callee, context, env, new Set());
  return kind.kind === "local-function" ? kind.fn : null;
}

function judgeCheckout(call, held, context, env) {
  const name = calleeName(call.callee);
  if (
    !name ||
    !env.checkoutHelpers.has(name) ||
    localFunction(unwrapExpression(call.callee), context, env)
  ) {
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
  const hit = strongest(effects, held);
  if (hit) return hit;
  if (effects.some((effect) => effect.type === "pool")) return null;
  return {
    certainty: "unknown",
    client: held.values().next().value?.name ?? "client",
  };
}

function invokedCall(call, context, env) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "call") return null;
  const target = unwrapExpression(callee.object);
  const extracted =
    target?.type === "MemberExpression"
      ? memberCheckout(target, context, env)
      : identifierCheckout(target, context, env);
  if (extracted?.method !== "query" && extracted?.method !== "connect") return null;
  const receiver = call.arguments?.[0];
  if (!receiver || receiver.type === "SpreadElement") {
    return { type: "unknown", method: extracted.method };
  }
  const effect = receiverEffect(receiver, null, context, env);
  return effect ? { ...effect, method: extracted.method } : null;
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
    if (method === "call") {
      const hit = matchHeld(held, invokedCall(call, context, env));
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
  const fn = isFunction(callee) ? callee : localFunction(callee, context, env);
  if (fn) {
    const effects = effectsOf(fn, context, env).map((effect) =>
      effect.type === "param"
        ? argumentEffect(call.arguments, effect.index, null, context, env)
        : effect,
    );
    const hit = strongest(effects.filter(Boolean), held);
    if (hit) report(call, hit);
    return;
  }
  const checkout = judgeCheckout(call, held, context, env);
  if (checkout) report(call, checkout);
}

module.exports = { effectsOf, invokedCall, judgePoolCall, parameterIndex, receiverEffect };
