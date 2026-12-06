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

function defaultArgState(node, context) {
  const value = unwrapExpression(node);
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

function resolveGuard(guard, items, fn, context) {
  for (let i = 0; i <= guard.index && i < items.length; i += 1) {
    if (items[i]?.type === "SpreadElement") return "spread";
  }
  if (fn && guard.index < items.length) {
    const rawArg = unwrapExpression(items[guard.index]);
    const forwarded =
      rawArg?.type === "Identifier" ? poolApi().parameterIndex(fn, rawArg, context) : -1;
    if (forwarded >= 0 && !writtenBesides(resolveVariable(rawArg, context), rawArg)) {
      const start = fn.params?.[0]?.type === "Identifier" && fn.params[0].name === "this" ? 1 : 0;
      const param = fn.params?.[forwarded + start];
      if (param?.type === "AssignmentPattern" && param.right) {
        const fb = defaultArgState(param.right, context);
        if (fb === false) return false;
        return {
          keep: { index: forwarded, uncertain: Boolean(guard.uncertain || fb === "maybe") },
        };
      }
      return { keep: { index: forwarded, uncertain: Boolean(guard.uncertain) } };
    }
  }
  const state = guard.index >= items.length ? true : defaultArgState(items[guard.index], context);
  if (state === false) return false;
  return { uncertain: Boolean(guard.uncertain || state === "maybe") };
}

function resolveDefault(effect, node, fn, context) {
  if (!effect.defaultGuards?.length) return effect;
  const items = node.arguments ?? [];
  const kept = [];
  let uncertain = Boolean(effect.uncertain);
  for (const guard of effect.defaultGuards) {
    const res = resolveGuard(guard, items, fn, context);
    if (res === false) return null;
    if (res === "spread") return mergeReleased({ type: "unknown" }, effect.releasedVars);
    if (res.keep) kept.push(res.keep);
    else if (res.uncertain) uncertain = true;
  }
  const clean = { ...effect };
  if (kept.length) clean.defaultGuards = kept;
  else delete clean.defaultGuards;
  if (uncertain) clean.uncertain = true;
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
  const mapped = [];
  for (const effect of effectsOf(fn, context, env)) {
    const base = resolveDefault(effect, call, null, context);
    if (!base) continue;
    const resolved =
      base.type === "param"
        ? mergeReleased(
            {
              ...argumentEffect(call.arguments, base.index, null, context, env),
              ...(base.uncertain ? { uncertain: true } : {}),
            },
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
  helperEffects,
  invokedCall,
  judgeCheckout,
  judgeForeignPoolArg,
  localFunction,
  mergeReleased,
  resolveDefault,
};
