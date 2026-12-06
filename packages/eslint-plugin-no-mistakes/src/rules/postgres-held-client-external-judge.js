"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { storedPromiseTargets } = require("./postgres-held-client-await");
const { allowed, describeCall } = require("./postgres-held-client-external");
const { resolveLocal } = require("./postgres-held-client-external-effects");
const { isReleasedIn } = require("./postgres-held-client-pool");
const { isAwaited } = require("./postgres-held-client-await");

function activeClient(held, releasedVars, env) {
  for (const [holdKey, info] of held.entries()) {
    if (!isReleasedIn(holdKey, info, releasedVars, env)) return info;
  }
  return null;
}

function strongest(effects, held, env) {
  let fallback = null;
  for (const effect of effects) {
    if (!effect || (effect.certainty !== "definite" && effect.certainty !== "unknown")) continue;
    const client = activeClient(held, effect.releasedVars, env);
    if (!client) continue;
    const hit = { ...effect, client: client.name || "client" };
    if (hit.certainty === "definite") return hit;
    fallback ??= hit;
  }
  return fallback;
}

function judgeExternalCall(call, held, context, env, parents, report) {
  if (
    !call ||
    held.size === 0 ||
    !isAwaited(call, parents, context) ||
    allowed(call, env, context)
  ) {
    return;
  }
  if (isFunction(unwrapExpression(call.callee))) return;
  const effect = describeCall(call, null, context, env);
  const hit =
    effect?.certainty === "local"
      ? strongest(
          resolveLocal(effect.fn, call, null, parents, context, env, effect.offset ?? 0),
          held,
          env,
        )
      : strongest([effect], held, env);
  if (hit) report(call, hit);
}

function judgeExternalAwait(awaitNode, held, context, env, parents, report) {
  if (!awaitNode || held.size === 0) return;
  const stored = storedPromiseTargets(awaitNode, context, parents);
  if (!stored) return;
  const hits = [];
  for (const call of stored.calls) {
    if (allowed(call, env, context)) continue;
    const effect = describeCall(call, null, context, env);
    const resolved =
      effect?.certainty === "local"
        ? resolveLocal(effect.fn, call, null, parents, context, env, effect.offset ?? 0)
        : [effect];
    for (const item of resolved) {
      if (!item) continue;
      hits.push(
        stored.uncertain && item.certainty === "definite"
          ? { ...item, certainty: "unknown" }
          : item,
      );
    }
  }
  const hit = strongest(hits, held, env);
  if (hit) report(awaitNode, hit);
}

module.exports = { judgeExternalAwait, judgeExternalCall };
