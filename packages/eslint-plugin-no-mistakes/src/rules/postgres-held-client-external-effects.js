"use strict";

const { isFunction } = require("./async-ast");
const { awaitedCalls, dedupe } = require("./postgres-held-client-external-summary");

function externalApi() {
  return require("./postgres-held-client-external");
}

function mergeReleased(effect, releasedVars) {
  if (!releasedVars?.size && !effect?.releasedVars?.size) return effect;
  const merged = new Set(effect.releasedVars ?? []);
  for (const variable of releasedVars ?? []) merged.add(variable);
  return { ...effect, releasedVars: merged };
}

function applyList(effects, call, owner, ctx, offset = 0) {
  const mapped = [];
  for (const effect of effects) {
    mapped.push(...applyEffect(effect, call, owner, ctx, offset));
  }
  return mapped;
}

function expandLocal(fn, call, owner, ctx, offset, releasedVars) {
  const active = (ctx.env.externalExpanding ??= new Set());
  if (active.has(fn)) return [];
  const summary = functionEffects(fn, ctx);
  active.add(fn);
  try {
    const expanded = applyList(summary, call, owner, ctx, offset);
    return releasedVars?.size
      ? expanded.map((item) => mergeReleased(item, releasedVars))
      : expanded;
  } finally {
    active.delete(fn);
  }
}

function applyEffect(effect, call, owner, ctx, offset = 0) {
  if (effect?.certainty === "invoke") return applyInvoke(effect, call, owner, ctx, offset);
  if (effect?.certainty !== "param") return effect ? [effect] : [];
  const shifted = offset ? { ...effect, index: effect.index + offset } : effect;
  const mapped = externalApi().mapArgument(shifted, call, owner, ctx.context, ctx.env);
  if (!mapped) return [];
  if (mapped.certainty === "local") {
    if (effect.method && effect.name === "call" && effect.call) {
      const inner = expandLocal(
        mapped.fn,
        effect.call,
        effect.ownerFn,
        ctx,
        1,
        effect.releasedVars,
      );
      return applyList(inner, call, owner, ctx, offset);
    }
    if (effect.method && effect.name === "apply") {
      return [mergeReleased({ certainty: "unknown", name: "apply" }, effect.releasedVars)];
    }
    return expandLocal(mapped.fn, call, owner, ctx, 0, effect.releasedVars);
  }
  return [mergeReleased(mapped, effect.releasedVars)];
}

function applyInvoke(effect, call, owner, ctx, offset = 0) {
  const bound = externalApi().mapArgument(
    { certainty: "param", index: effect.index + offset, method: false, name: effect.name },
    call,
    owner,
    ctx.context,
    ctx.env,
  );
  if (bound?.certainty === "local") {
    const active = (ctx.env.externalExpanding ??= new Set());
    if (active.has(bound.fn)) return [];
    const summary = functionEffects(bound.fn, ctx);
    active.add(bound.fn);
    let effects;
    try {
      effects = applyList(summary, effect.call, effect.ownerFn, ctx, effect.offset ?? 0);
      for (const bridge of effect.bridges ?? []) {
        effects = applyList(effects, bridge.call, bridge.ownerFn, ctx, bridge.offset ?? 0);
      }
      effects = applyList(effects, call, owner, ctx, offset);
    } finally {
      active.delete(bound.fn);
    }
    return effect.releasedVars?.size
      ? effects.map((item) => mergeReleased(item, effect.releasedVars))
      : effects;
  }
  if (bound?.certainty === "param") {
    return [
      {
        certainty: "invoke",
        index: bound.index,
        name: bound.name,
        call: effect.call,
        ownerFn: effect.ownerFn,
        offset: effect.offset ?? 0,
        releasedVars: effect.releasedVars,
        bridges: [...(effect.bridges ?? []), { call, ownerFn: owner, offset }],
      },
    ];
  }
  return bound ? [mergeReleased(bound, effect.releasedVars)] : [];
}

function functionEffects(fn, ctx) {
  const { parents, context, env, stack } = ctx;
  if (env.externalEffects?.has(fn)) return env.externalEffects.get(fn);
  if (!isFunction(fn)) return [];
  if (stack.has(fn)) {
    env.externalIncomplete ??= new Set();
    for (const frame of stack) env.externalIncomplete.add(frame);
    return [];
  }
  stack.add(fn);
  const { allowed, describeCall } = externalApi();
  const effects = [];
  for (const { call, releasedVars, uncertain } of awaitedCalls(fn, parents, context)) {
    if (allowed(call, env, context)) continue;
    const effect = describeCall(call, fn, context, env);
    if (!effect) continue;
    const base =
      uncertain && effect.certainty === "definite"
        ? { certainty: "unknown", name: effect.name }
        : effect;
    if (base.certainty === "local") {
      effects.push(...expandLocal(base.fn, call, fn, ctx, base.offset ?? 0, releasedVars));
      continue;
    }
    if (base.certainty === "param" && base.method === false) {
      effects.push(
        mergeReleased(
          { certainty: "invoke", index: base.index, name: base.name, call, ownerFn: fn },
          releasedVars,
        ),
      );
      continue;
    }
    effects.push(mergeReleased(base, releasedVars));
  }
  stack.delete(fn);
  const unique = dedupe(effects, fn, context, env);
  if (env.externalIncomplete?.delete(fn)) return unique;
  env.externalEffects ??= new WeakMap();
  env.externalEffects.set(fn, unique);
  return unique;
}

function resolveLocal(fn, call, owner, parents, context, env, offset = 0) {
  return expandLocal(fn, call, owner, { parents, context, env, stack: new Set() }, offset, null);
}

module.exports = { resolveLocal };
