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
      const stored = storedPromiseTargets(current, context, parents);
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

function releasedParamSet(fn, releasedVars, context) {
  if (!fn?.params?.length || !releasedVars?.size) return null;
  const start = fn.params[0]?.type === "Identifier" && fn.params[0].name === "this" ? 1 : 0;
  const params = new Set();
  for (let index = start; index < fn.params.length; index += 1) {
    let param = fn.params[index];
    if (param?.type === "TSParameterProperty") param = param.parameter;
    if (param?.type === "AssignmentPattern") param = param.left;
    if (param?.type !== "Identifier") continue;
    const variable = resolveVariable(param, context);
    if (variable && releasedVars.has(variable)) params.add(index - start);
  }
  return params.size ? params : null;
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
  const releasedParams = releasedParamSet(fn, releasedVars, context);
  if (!releasedParams) return found;
  return found.map((entry) => ({ ...entry, releasedParams: new Set(releasedParams) }));
}

function varId(variable, env) {
  const ids = (env.bindingIds ??= new WeakMap());
  let id = ids.get(variable);
  if (id === undefined) ids.set(variable, (id = env.bindingNext = (env.bindingNext ?? 0) + 1));
  return `v${id}`;
}

function nodeId(node, env) {
  if (!node || typeof node !== "object") return 0;
  const ids = (env.nodeIds ??= new WeakMap());
  let id = ids.get(node);
  if (id === undefined) ids.set(node, (id = env.nodeNext = (env.nodeNext ?? 0) + 1));
  return id;
}

function bindingKey(expression, context, env) {
  const variable = resolveVariable(expression, context);
  return variable ? varId(variable, env) : `n${nodeId(expression, env)}`;
}

function argumentKey(argument, fn, context, env) {
  const expression = unwrapExpression(argument);
  if (expression?.type === "Identifier") {
    const index = parameterIndex(fn, expression, context);
    return index >= 0 ? `p${index}` : bindingKey(expression, context, env);
  }
  return expression ? `n${nodeId(expression, env)}` : "0";
}

function callSignature(call, ownerFn, bridges, fn, context, env) {
  const args = (call?.arguments ?? [])
    .map((argument) => argumentKey(argument, fn, context, env))
    .join(",");
  const chain = (bridges ?? [])
    .map(
      (bridge) =>
        `${nodeId(bridge.ownerFn, env)}@${nodeId(bridge.call, env)}:${bridge.offset ?? 0}`,
    )
    .join(">");
  return `${nodeId(ownerFn, env)}:${args}:${chain}`;
}

function effectKey(effect, fn, context, env) {
  const relSig = effect.releasedVars
    ? [...effect.releasedVars]
        .map((v) => varId(v, env))
        .sort()
        .join(",")
    : "";
  const relParams = effect.releasedParams
    ? [...effect.releasedParams].sort((a, b) => a - b).join(",")
    : "";
  if (effect.certainty === "invoke") {
    const callSig = callSignature(effect.call, effect.ownerFn, effect.bridges, fn, context, env);
    return `invoke:${effect.index}:${effect.offset ?? 0}:${callSig}:${relSig}:${relParams}`;
  }
  if (effect.certainty === "param") {
    const callSig = effect.call
      ? callSignature(effect.call, effect.ownerFn, effect.bridges, fn, context, env)
      : "";
    return `param:${effect.index}:${effect.method}:${effect.name}:${callSig}:${relSig}:${relParams}`;
  }
  return `${effect.certainty}:${effect.name}:${relSig}:${relParams}`;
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

function mergeReleased(effect, releasedVars, releasedParams) {
  if (!releasedVars?.size && !releasedParams?.size) return effect;
  const vars = new Set(effect.releasedVars ?? []);
  for (const variable of releasedVars ?? []) vars.add(variable);
  const params = new Set(effect.releasedParams ?? []);
  for (const index of releasedParams ?? []) params.add(index);
  return {
    ...effect,
    releasedVars: vars.size ? vars : undefined,
    releasedParams: params.size ? params : undefined,
  };
}

function translateReleased(effect, call, owner, offset, ctx) {
  if (!effect?.releasedParams?.size) return effect;
  const args = call?.arguments ?? [];
  const vars = new Set(effect.releasedVars ?? []);
  const params = new Set();
  for (const index of effect.releasedParams) {
    const pos = index + offset;
    if (pos < 0 || pos >= args.length) continue;
    let spread = false;
    for (let i = 0; i <= pos; i += 1) {
      if (args[i]?.type === "SpreadElement") spread = true;
    }
    if (spread) continue;
    const arg = unwrapExpression(args[pos]);
    const variable = arg?.type === "Identifier" ? resolveVariable(arg, ctx.context) : null;
    if (!variable) continue;
    vars.add(variable);
    const ownerParam = owner ? parameterIndex(owner, arg, ctx.context) : -1;
    if (ownerParam >= 0) params.add(ownerParam);
  }
  return {
    ...effect,
    releasedVars: vars.size ? vars : undefined,
    releasedParams: params.size ? params : undefined,
  };
}

module.exports = { awaitedCalls, dedupe, mergeReleased, translateReleased };
