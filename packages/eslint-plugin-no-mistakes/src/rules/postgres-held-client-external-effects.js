"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { isAwaited } = require("./postgres-held-client-await");
const { parameterIndex } = require("./postgres-held-client-pool");

function externalApi() {
  return require("./postgres-held-client-external");
}

function awaitedCalls(fn, parents, context) {
  const found = [];
  const keys = context.sourceCode?.visitorKeys ?? {};
  const walk = (node) => {
    if (!node || typeof node.type !== "string") return;
    if (isFunction(node) && node !== fn) return;
    if (node.type === "CallExpression" && isAwaited(node, parents, context)) found.push(node);
    for (const key of keys[node.type] ?? []) {
      const value = node[key];
      if (Array.isArray(value)) value.forEach(walk);
      else walk(value);
    }
  };
  walk(fn.body);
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
  if (effect.certainty === "invoke") {
    const args = (effect.call.arguments ?? []).map((argument) =>
      argumentKey(argument, fn, context, env),
    );
    const bridges = (effect.bridges ?? []).map(
      (bridge) => `${bridge.ownerFn?.start ?? 0}@${bridge.call.start}`,
    );
    return `invoke:${effect.index}:${args.join(",")}:${effect.ownerFn?.start ?? 0}:${bridges.join(">")}`;
  }
  if (effect.certainty === "param") return `param:${effect.index}:${effect.method}:${effect.name}`;
  return `${effect.certainty}:${effect.name}`;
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

function applyList(effects, call, owner, parents, context, env, stack) {
  const mapped = [];
  for (const effect of effects) {
    mapped.push(...applyEffect(effect, call, owner, parents, context, env, stack));
  }
  return mapped;
}

function applyEffect(effect, call, owner, parents, context, env, stack) {
  if (effect?.certainty === "invoke")
    return applyInvoke(effect, call, owner, parents, context, env, stack);
  if (effect?.certainty !== "param") return effect ? [effect] : [];
  const mapped = externalApi().mapArgument(effect, call, owner, context, env);
  if (!mapped) return [];
  if (mapped.certainty === "local") {
    return applyList(
      functionEffects(mapped.fn, parents, context, env, stack),
      call,
      owner,
      parents,
      context,
      env,
      stack,
    );
  }
  return [mapped];
}

function applyInvoke(effect, call, owner, parents, context, env, stack) {
  const bound = externalApi().mapArgument(
    { certainty: "param", index: effect.index, method: false, name: effect.name },
    call,
    owner,
    context,
    env,
  );
  if (bound?.certainty === "local") {
    const active = (env.externalExpanding ??= new Set());
    if (active.has(bound.fn)) return [];
    const summary = functionEffects(bound.fn, parents, context, env, stack);
    active.add(bound.fn);
    let effects;
    try {
      effects = applyList(summary, effect.call, effect.ownerFn, parents, context, env, stack);
      for (const bridge of effect.bridges ?? []) {
        effects = applyList(effects, bridge.call, bridge.ownerFn, parents, context, env, stack);
      }
      effects = applyList(effects, call, owner, parents, context, env, stack);
    } finally {
      active.delete(bound.fn);
    }
    return effects;
  }
  if (bound?.certainty === "param") {
    return [
      {
        certainty: "invoke",
        index: bound.index,
        name: bound.name,
        call: effect.call,
        ownerFn: effect.ownerFn,
        bridges: [...(effect.bridges ?? []), { call, ownerFn: owner }],
      },
    ];
  }
  return bound ? [bound] : [];
}

function functionEffects(fn, parents, context, env, stack) {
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
  for (const call of awaitedCalls(fn, parents, context)) {
    if (allowed(call, env)) continue;
    const effect = describeCall(call, fn, context, env);
    if (!effect) continue;
    if (effect.certainty === "local") {
      effects.push(
        ...applyList(
          functionEffects(effect.fn, parents, context, env, stack),
          call,
          fn,
          parents,
          context,
          env,
          stack,
        ),
      );
      continue;
    }
    if (effect.certainty === "param" && effect.method === false) {
      effects.push({
        certainty: "invoke",
        index: effect.index,
        name: effect.name,
        call,
        ownerFn: fn,
      });
      continue;
    }
    effects.push(effect);
  }
  stack.delete(fn);
  const unique = dedupe(effects, fn, context, env);
  if (env.externalIncomplete?.delete(fn)) return unique;
  env.externalEffects ??= new WeakMap();
  env.externalEffects.set(fn, unique);
  return unique;
}

function resolveLocal(fn, call, owner, parents, context, env) {
  const stack = new Set();
  return applyList(
    functionEffects(fn, parents, context, env, stack),
    call,
    owner,
    parents,
    context,
    env,
    stack,
  );
}

module.exports = { resolveLocal };
