"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { calleeName, classify, writtenBesides } = require("./postgres-held-client-classify");
const { identifierCheckout, memberCheckout } = require("./postgres-held-client-checkout");
const { argumentEffect, effectsOf } = require("./postgres-held-client-extract");

function poolApi() {
  return require("./postgres-held-client-pool");
}

function defaultExecuted(index, args, context) {
  const items = args ?? [];
  for (let i = 0; i <= index && i < items.length; i += 1) {
    if (items[i]?.type === "SpreadElement") return "spread";
  }
  if (index >= items.length) return true;
  const value = unwrapExpression(items[index]);
  if (!value) return true;
  if (value.type === "UnaryExpression" && value.operator === "void") return true;
  if (value.type === "Identifier") {
    const variable = resolveVariable(value, context);
    if (value.name === "undefined" && (!variable || variable.defs.length === 0)) return true;
    if (!variable || variable.defs.length !== 1 || writtenBesides(variable, value)) return "maybe";
    const def = variable.defs[0];
    if (def.type === "Parameter" || (def.type === "Variable" && !def.node?.init)) return "maybe";
  }
  return false;
}

function resolveDefault(effect, node, fn, context) {
  if (effect.defaultFor === undefined) return effect;
  const idx = effect.defaultFor;
  const items = node.arguments ?? [];
  const hasSpread = items.slice(0, idx + 1).some((item) => item?.type === "SpreadElement");
  const rawArg = !hasSpread ? unwrapExpression(items[idx]) : null;
  const forwarded =
    rawArg?.type === "Identifier" ? poolApi().parameterIndex(fn, rawArg, context) : -1;
  if (forwarded >= 0 && !writtenBesides(resolveVariable(rawArg, context), rawArg)) {
    return { ...effect, defaultFor: forwarded };
  }
  const defState = defaultExecuted(idx, items, context);
  if (defState === false) return null;
  if (defState === "spread") return mergeReleased({ type: "unknown" }, effect.releasedVars);
  const clean = defState === "maybe" ? { ...effect, uncertain: true } : { ...effect };
  delete clean.defaultFor;
  return clean;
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
  if (fn?.generator) return null;
  const mapped = [];
  for (const effect of effectsOf(fn, context, env)) {
    let uncertain = effect.uncertain;
    if (effect.defaultFor !== undefined) {
      const state = defaultExecuted(effect.defaultFor, call.arguments, context);
      if (state === false) continue;
      if (state === "spread") {
        mapped.push(mergeReleased({ type: "unknown" }, effect.releasedVars));
        continue;
      }
      if (state === "maybe") uncertain = true;
    }
    const base = uncertain ? { ...effect, uncertain: true } : effect;
    const resolved =
      base.type === "param"
        ? mergeReleased(
            { ...argumentEffect(call.arguments, base.index, null, context, env), uncertain },
            base.releasedVars,
          )
        : base;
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
  resolveDefault,
};
