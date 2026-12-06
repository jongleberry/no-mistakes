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

module.exports = { DEFAULT_EXTERNAL_MODULES, heldClientEnv, heldEffectCache };
