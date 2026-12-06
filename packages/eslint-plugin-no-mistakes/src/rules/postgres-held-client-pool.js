"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { classify, writtenBesides } = require("./postgres-held-client-classify");
const { localObjectProperty } = require("./postgres-held-client-calls");
const { identifierCheckout, memberCheckout } = require("./postgres-held-client-checkout");
const { effectsOf } = require("./postgres-held-client-extract");
const { transactionCallback } = require("./postgres-held-client-holds");
const {
  helperEffects,
  invokedCall,
  judgeCheckout,
  judgeForeignPoolArg,
  localFunction,
} = require("./postgres-held-client-judge");

function paramId(param) {
  if (param?.type === "TSParameterProperty") return paramId(param.parameter);
  if (param?.type === "Identifier") return param;
  if (param?.type === "AssignmentPattern" && param.left?.type === "Identifier") return param.left;
  return null;
}

function parameterIndex(fn, node, context) {
  if (!fn?.params?.length || node?.type !== "Identifier") return -1;
  const variable = resolveVariable(node, context);
  if (!variable) return -1;
  const start = fn.params[0]?.type === "Identifier" && fn.params[0].name === "this" ? 1 : 0;
  for (let index = start; index < fn.params.length; index += 1) {
    const id = paramId(fn.params[index]);
    if (id && resolveVariable(id, context) === variable) return index - start;
  }
  return -1;
}

function receiverEffect(node, owner, context, env) {
  const expression = unwrapExpression(node);
  if (!expression) return { type: "unknown" };
  if (owner && expression.type === "Identifier") {
    const index = parameterIndex(owner, expression, context);
    if (index >= 0) {
      if (writtenBesides(resolveVariable(expression, context), expression))
        return { type: "unknown" };
      return { type: "param", index };
    }
  }
  const kind = classify(expression, context, env, new Set());
  if (kind.kind === "pool") return { type: "pool", key: kind.key ?? kind.variable };
  if (kind.kind === "unknown") return { type: "unknown" };
  return null;
}

function isReleasedIn(holdKey, info, releasedVars, env) {
  if (!releasedVars?.size) return false;
  if (info.releaseVariable && releasedVars.has(info.releaseVariable)) return true;
  if (!env.heldBindings) return false;
  for (const variable of releasedVars) {
    if (env.heldBindings.get(variable) === holdKey) return true;
  }
  return false;
}

function matchHeld(held, effect, env) {
  if (!effect || held.size === 0) return null;
  const active = [];
  for (const [holdKey, info] of held.entries()) {
    if (!isReleasedIn(holdKey, info, effect.releasedVars, env)) active.push(info);
  }
  if (active.length === 0) return null;
  if (effect.type === "pool" && effect.key != null) {
    for (const info of active) {
      if (!info.unknownPool && info.poolKey === effect.key) {
        return { certainty: effect.uncertain ? "unknown" : "definite", client: info.name };
      }
    }
    for (const info of active) {
      if (info.unknownPool) return { certainty: "unknown", client: info.name };
    }
    return null;
  }
  if (effect.type !== "unknown") return null;
  return { certainty: "unknown", client: active[0].name };
}

function strongest(effects, held, env) {
  let unknown = null;
  for (const effect of effects) {
    const hit = matchHeld(held, effect, env);
    if (hit?.certainty === "definite") return hit;
    if (hit?.certainty === "unknown") unknown = hit;
  }
  return unknown;
}

function judgeMemberCall(call, callee, held, context, env, report) {
  const method = memberPropertyName(callee);
  if (method) {
    const prop = localObjectProperty(callee.object, method, context, new Set());
    if (prop?.value && isFunction(unwrapExpression(prop.value))) {
      const hit = helperEffects(unwrapExpression(prop.value), call, held, context, env);
      if (hit) report(call, hit);
      return;
    }
  }
  if (method === "query" || method === "connect" || !method) {
    const hit = matchHeld(held, memberCheckout(callee, context, env), env);
    if (hit) report(call, hit);
    return;
  }
  if (method === "call") {
    const hit = matchHeld(held, invokedCall(call, context, env), env);
    if (hit) report(call, hit);
    return;
  }
  if (classify(callee.object, context, env, new Set()).kind === "foreign") {
    const hit = judgeForeignPoolArg(call, held, context, env);
    if (hit) report(call, hit);
  }
}

function judgePoolCall(call, held, context, env, report) {
  if (!call || held.size === 0) return;
  const callee = unwrapExpression(call.callee);
  if (!callee) return;
  if (callee.type === "MemberExpression") {
    judgeMemberCall(call, callee, held, context, env, report);
    return;
  }
  const extracted = identifierCheckout(callee, context, env);
  if (extracted) {
    const hit = matchHeld(held, extracted, env);
    if (hit) report(call, hit);
    return;
  }
  const fn = isFunction(callee) ? null : localFunction(callee, context, env);
  if (fn) {
    const hit = helperEffects(fn, call, held, context, env);
    if (hit) report(call, hit);
    return;
  }
  const tx = transactionCallback(call, context, env);
  if (tx) {
    const effect = tx.hold.unknownPool
      ? { type: "unknown" }
      : { type: "pool", key: tx.hold.poolKey };
    const hit = matchHeld(held, effect, env);
    if (hit) report(call, hit);
    return;
  }
  const checkout = judgeCheckout(call, held, context, env);
  if (checkout) {
    report(call, checkout);
    return;
  }
  if (
    callee.type === "Identifier" &&
    classify(callee, context, env, new Set()).kind === "foreign"
  ) {
    const hit = judgeForeignPoolArg(call, held, context, env);
    if (hit) report(call, hit);
  }
}

module.exports = {
  effectsOf,
  invokedCall,
  isReleasedIn,
  judgePoolCall,
  matchHeld,
  parameterIndex,
  receiverEffect,
  strongest,
};
