"use strict";

const { isFunction } = require("./async-ast");
const {
  awaitedCalls,
  dedupe,
  mergeReleased,
  translateReleased,
} = require("./postgres-held-client-external-summary");

function externalApi() {
  return require("./postgres-held-client-external");
}

function applyList(effects, call, owner, ctx, offset = 0) {
  const mapped = [];
  for (const effect of effects) {
    mapped.push(...applyEffect(effect, call, owner, ctx, offset));
  }
  return mapped;
}

function expandLocal(fn, call, owner, ctx, offset, releasedVars, releasedParams) {
  const active = (ctx.env.externalExpanding ??= new Set());
  if (active.has(fn)) return [];
  const summary = functionEffects(fn, ctx);
  active.add(fn);
  try {
    const expanded = applyList(summary, call, owner, ctx, offset);
    return expanded.map((item) => mergeReleased(item, releasedVars, releasedParams));
  } finally {
    active.delete(fn);
  }
}

function applyBridged(fn, effect, call, owner, ctx, offset, initOffset) {
  let chained = expandLocal(fn, effect.call, effect.ownerFn, ctx, initOffset);
  for (const bridge of effect.bridges ?? []) {
    chained = applyList(chained, bridge.call, bridge.ownerFn, ctx, bridge.offset ?? 0);
  }
  chained = applyList(chained, call, owner, ctx, offset);
  return chained.map((item) => mergeReleased(item, effect.releasedVars, effect.releasedParams));
}

function applyEffect(effect, call, owner, ctx, offset = 0) {
  if (!effect) return [];
  const translated = translateReleased(effect, call, owner, offset, ctx);
  if (translated.certainty === "invoke") return applyInvoke(translated, call, owner, ctx, offset);
  if (translated.certainty !== "param") return [translated];
  const shifted = offset ? { ...translated, index: translated.index + offset } : translated;
  const mapped = externalApi().mapArgument(shifted, call, owner, ctx.context, ctx.env);
  if (!mapped) return [];
  if (mapped.certainty === "local") {
    if (translated.method && translated.name === "apply") {
      return [
        mergeReleased(
          { certainty: "unknown", name: "apply" },
          translated.releasedVars,
          translated.releasedParams,
        ),
      ];
    }
    if (translated.method && translated.call) {
      return applyBridged(
        mapped.fn,
        translated,
        call,
        owner,
        ctx,
        offset,
        translated.name === "call" ? 1 : 0,
      );
    }
    return expandLocal(
      mapped.fn,
      call,
      owner,
      ctx,
      0,
      translated.releasedVars,
      translated.releasedParams,
    );
  }
  if (mapped.certainty === "param") {
    const bridged = {
      ...mapped,
      bridges: [...(translated.bridges ?? []), { call, ownerFn: owner, offset }],
    };
    return [mergeReleased(bridged, translated.releasedVars, translated.releasedParams)];
  }
  return [mergeReleased(mapped, translated.releasedVars, translated.releasedParams)];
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
    return effects.map((item) => mergeReleased(item, effect.releasedVars, effect.releasedParams));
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
        releasedParams: effect.releasedParams,
        bridges: [...(effect.bridges ?? []), { call, ownerFn: owner, offset }],
      },
    ];
  }
  return bound ? [mergeReleased(bound, effect.releasedVars, effect.releasedParams)] : [];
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
  for (const { call, releasedVars, releasedParams, uncertain } of awaitedCalls(
    fn,
    parents,
    context,
  )) {
    if (allowed(call, env, context)) continue;
    const effect = describeCall(call, fn, context, env);
    if (!effect) continue;
    const base =
      uncertain && effect.certainty === "definite"
        ? { certainty: "unknown", name: effect.name }
        : effect;
    if (base.certainty === "local") {
      effects.push(
        ...expandLocal(base.fn, call, fn, ctx, base.offset ?? 0, releasedVars, releasedParams),
      );
      continue;
    }
    if (base.certainty === "param" && base.method === false) {
      effects.push(
        mergeReleased(
          { certainty: "invoke", index: base.index, name: base.name, call, ownerFn: fn },
          releasedVars,
          releasedParams,
        ),
      );
      continue;
    }
    effects.push(mergeReleased(base, releasedVars, releasedParams));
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
