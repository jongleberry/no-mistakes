"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { isAwaited, storedPromiseTargets } = require("./postgres-held-client-await");
const { straightRelease } = require("./postgres-held-client-extract");
const { parameterIndex } = require("./postgres-held-client-pool");

function collectAwaitedInNode(node, fn, parents, context, releasedVars, found) {
  const keys = context.sourceCode?.visitorKeys ?? {};
  const walk = (current) => {
    if (!current || typeof current.type !== "string") return;
    if (isFunction(current) && current !== fn) return;
    if (current.type === "CallExpression" && isAwaited(current, parents, context)) {
      found.push({ call: current, releasedVars: new Set(releasedVars) });
    } else if (current.type === "AwaitExpression") {
      const stored = storedPromiseTargets(current, context);
      if (stored) {
        for (const call of stored.calls) {
          found.push({
            call,
            releasedVars: new Set(releasedVars),
            uncertain: stored.uncertain,
          });
        }
      }
    }
    for (const key of keys[current.type] ?? []) {
      const value = current[key];
      if (Array.isArray(value)) value.forEach(walk);
      else walk(value);
    }
  };
  walk(node);
}

function awaitedCalls(fn, parents, context) {
  const found = [];
  const releasedVars = new Set();
  if (fn.body?.type === "BlockStatement") {
    let prefix = true;
    for (const stmt of fn.body.body ?? []) {
      if (prefix && straightRelease(stmt, releasedVars, context)) continue;
      prefix = false;
      collectAwaitedInNode(stmt, fn, parents, context, releasedVars, found);
    }
  } else {
    collectAwaitedInNode(fn.body, fn, parents, context, releasedVars, found);
  }
  return found;
}

function bindingKey(expression, context, env) {
  const variable = resolveVariable(expression, context);
  if (!variable) return `n${expression.start}`;
  const ids = (env.bindingIds ??= new WeakMap());
  let id = ids.get(variable);
  if (id === undefined) ids.set(variable, (id = env.bindingNext = (env.bindingNext ?? 0) + 1));
  return `v${id}`;
}

function argumentKey(argument, fn, context, env) {
  const expression = unwrapExpression(argument);
  if (expression?.type === "Identifier") {
    const index = parameterIndex(fn, expression, context);
    return index >= 0 ? `p${index}` : bindingKey(expression, context, env);
  }
  return String(expression?.start ?? 0);
}

function effectKey(effect, fn, context, env) {
  const rel = effect.releasedVars
    ? [...effect.releasedVars].map((v) => bindingKey({ start: 0, __var: v }, context, env))
    : [];
  const relSig = effect.releasedVars
    ? [...effect.releasedVars]
        .map((v) => {
          const ids = (env.bindingIds ??= new WeakMap());
          let id = ids.get(v);
          if (id === undefined) ids.set(v, (id = env.bindingNext = (env.bindingNext ?? 0) + 1));
          return `v${id}`;
        })
        .sort()
        .join(",")
    : "";
  void rel;
  if (effect.certainty === "invoke") {
    const args = (effect.call.arguments ?? []).map((argument) =>
      argumentKey(argument, fn, context, env),
    );
    const bridges = (effect.bridges ?? []).map(
      (bridge) => `${bridge.ownerFn?.start ?? 0}@${bridge.call.start}:${bridge.offset ?? 0}`,
    );
    return `invoke:${effect.index}:${effect.offset ?? 0}:${args.join(",")}:${effect.ownerFn?.start ?? 0}:${bridges.join(">")}:${relSig}`;
  }
  if (effect.certainty === "param") {
    return `param:${effect.index}:${effect.method}:${effect.name}:${relSig}`;
  }
  return `${effect.certainty}:${effect.name}:${relSig}`;
}

function dedupe(effects, fn, context, env) {
  const seen = new Set();
  const unique = [];
  for (const effect of effects) {
    const key = effectKey(effect, fn, context, env);
    if (seen.has(key)) continue;
    seen.add(key);
    unique.push(effect);
  }
  return unique;
}

module.exports = { awaitedCalls, dedupe };
