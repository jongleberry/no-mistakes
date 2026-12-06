"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { calleeName, classify } = require("./postgres-held-client-classify");
const { identifierCheckout, memberCheckout } = require("./postgres-held-client-checkout");
const { argumentEffect, effectsOf } = require("./postgres-held-client-extract");

function poolApi() {
  return require("./postgres-held-client-pool");
}

function isUndefinedArg(arg, context) {
  const value = unwrapExpression(arg);
  if (!value) return true;
  if (value.type === "UnaryExpression" && value.operator === "void") return true;
  if (value.type === "Identifier" && value.name === "undefined") {
    const variable = resolveVariable(value, context);
    return !variable || variable.defs.length === 0;
  }
  return false;
}

function defaultExecuted(index, args, context) {
  const items = args ?? [];
  for (let i = 0; i <= index && i < items.length; i += 1) {
    if (items[i]?.type === "SpreadElement") return "spread";
  }
  return index >= items.length || isUndefinedArg(items[index], context);
}

function mergeReleased(effect, releasedVars) {
  if (!effect || !releasedVars?.size) return effect;
  const merged = new Set(effect.releasedVars ?? []);
  for (const variable of releasedVars) merged.add(variable);
  return { ...effect, releasedVars: merged };
}

function localFunction(callee, context, env) {
  if (callee?.type !== "Identifier") return null;
  const kind = classify(callee, context, env, new Set());
  return kind.kind === "local-function" ? kind.fn : null;
}

function helperEffects(fn, call, held, context, env) {
  const mapped = [];
  for (const effect of effectsOf(fn, context, env)) {
    if (effect.defaultFor !== undefined) {
      const state = defaultExecuted(effect.defaultFor, call.arguments, context);
      if (state === false) continue;
      if (state === "spread") {
        mapped.push(mergeReleased({ type: "unknown" }, effect.releasedVars));
        continue;
      }
    }
    const resolved =
      effect.type === "param"
        ? mergeReleased(
            argumentEffect(call.arguments, effect.index, null, context, env),
            effect.releasedVars,
          )
        : effect;
    if (resolved) mapped.push(resolved);
  }
  return poolApi().strongest(mapped, held, env);
}

function judgeCheckout(call, held, context, env) {
  const { receiverEffect, strongest } = poolApi();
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
  const hit = strongest(effects, held, env);
  if (hit) return hit;
  if (effects.some((effect) => effect.type === "pool")) return null;
  return {
    certainty: "unknown",
    client: held.values().next().value?.name ?? "client",
  };
}

function judgeForeignPoolArg(call, held, context, env) {
  const { matchHeld, receiverEffect } = poolApi();
  for (const arg of call.arguments ?? []) {
    if (!arg || arg.type === "SpreadElement") continue;
    const effect = receiverEffect(arg, null, context, env);
    if (effect?.type !== "pool") continue;
    const hit = matchHeld(held, effect, env);
    if (hit) return { certainty: "unknown", client: hit.client };
  }
  return null;
}

function invokedCall(call, context, env) {
  const { receiverEffect } = poolApi();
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

module.exports = {
  defaultExecuted,
  helperEffects,
  invokedCall,
  judgeCheckout,
  judgeForeignPoolArg,
  localFunction,
  mergeReleased,
};
