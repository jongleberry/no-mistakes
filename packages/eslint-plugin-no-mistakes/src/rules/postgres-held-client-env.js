"use strict";

const DEFAULT_EXTERNAL_MODULES = [
  "bullmq",
  "ioredis",
  "redis",
  "@valkey/valkey-glide",
  "@aws-sdk/client-s3",
  "openai",
];

function stringSet(values) {
  const names = new Set();
  if (!Array.isArray(values)) return names;
  for (const value of values) {
    if (typeof value === "string" && value) names.add(value);
  }
  return names;
}

const DEFAULT_TRANSACTION_FACTORY_END_METHODS = ["commit", "rollback"];

function factoryList(values) {
  const factories = [];
  if (!Array.isArray(values)) return factories;
  for (const entry of values) {
    if (!entry || typeof entry !== "object") continue;
    const mod = typeof entry.module === "string" ? entry.module.trim() : "";
    const exp = typeof entry.export === "string" ? entry.export.trim() : "";
    if (!mod || !exp) continue;
    const endMethods = Array.isArray(entry.endMethods)
      ? stringSet(entry.endMethods)
      : new Set(DEFAULT_TRANSACTION_FACTORY_END_METHODS);
    factories.push({
      module: mod,
      export: exp,
      endMethods,
      poolArgument: typeof entry.poolArgument === "number" ? entry.poolArgument : null,
    });
  }
  return factories;
}

function endHelperList(values) {
  const helpers = [];
  if (!Array.isArray(values)) return helpers;
  for (const entry of values) {
    if (!entry || typeof entry !== "object") continue;
    const mod = typeof entry.module === "string" ? entry.module.trim() : "";
    const exp = typeof entry.export === "string" ? entry.export.trim() : "";
    if (!mod || !exp) continue;
    helpers.push({
      module: mod,
      export: exp,
      transactionArgument:
        Number.isInteger(entry.transactionArgument) && entry.transactionArgument >= 0
          ? entry.transactionArgument
          : 0,
    });
  }
  return helpers;
}

function heldClientEnv(options = {}, { external = false } = {}) {
  const pgModules = new Set(["pg", ...stringSet(options.extraModules)]);
  const allowModules = stringSet(options.allowModules);
  const externalModules = new Set(external ? DEFAULT_EXTERNAL_MODULES : []);
  for (const name of stringSet(options.externalModules)) externalModules.add(name);
  for (const name of allowModules) externalModules.delete(name);
  for (const name of pgModules) externalModules.delete(name);
  return {
    allowModules,
    allowReceivers: stringSet(options.allowReceivers),
    checkoutHelpers: stringSet(options.checkoutHelpers),
    effects: new WeakMap(),
    externalModules,
    functionStack: new Set(),
    held: new Map(),
    pgModules,
    poolFactories: stringSet(options.poolFactories),
    transactionEndHelpers: endHelperList(options.transactionEndHelpers),
    transactionFactories: factoryList(options.transactionFactories),
    transactionHelpers: stringSet(options.transactionHelpers),
  };
}

const NO_CONTEXT = {};

function heldEffectCache(env) {
  const bindings = env.heldBindings ?? NO_CONTEXT;
  const params = env.paramExprs ?? NO_CONTEXT;
  const byBindings = (env.heldEffectCaches ??= new WeakMap());
  let byParams = byBindings.get(bindings);
  if (!byParams) byBindings.set(bindings, (byParams = new WeakMap()));
  let cache = byParams.get(params);
  if (!cache) byParams.set(params, (cache = new WeakMap()));
  return cache;
}

function keyId(value, env) {
  if (!value) return "";
  if (typeof value !== "object") return String(value);
  const ids = (env.effectKeyIds ??= new WeakMap());
  let id = ids.get(value);
  if (id === undefined) ids.set(value, (id = env.effectKeyNext = (env.effectKeyNext ?? 0) + 1));
  return String(id);
}

function dedupeEffects(effects, env) {
  const seen = new Set();
  const unique = [];
  for (const effect of effects) {
    const rel = effect.releasedVars
      ? [...effect.releasedVars]
          .map((v) => keyId(v, env))
          .sort()
          .join(",")
      : "";
    const guards = effect.defaultGuards
      ? effect.defaultGuards
          .map((g) => `${g.index}${g.uncertain ? "?" : ""}`)
          .sort()
          .join(",")
      : "";
    const sig = `${effect.type}:${keyId(effect.key, env)}:${effect.index ?? ""}:${effect.method ?? ""}:${guards}:${effect.uncertain ? "?" : ""}:${rel}`;
    if (seen.has(sig)) continue;
    seen.add(sig);
    unique.push(effect);
  }
  return unique;
}

module.exports = { DEFAULT_EXTERNAL_MODULES, dedupeEffects, heldClientEnv, heldEffectCache };
