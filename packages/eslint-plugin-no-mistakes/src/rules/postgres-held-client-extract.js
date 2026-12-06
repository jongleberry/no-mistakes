"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { calleeName, classify, writtenBesides } = require("./postgres-held-client-classify");
const { identifierCheckout } = require("./postgres-held-client-checkout");
const { dedupeEffects, heldEffectCache } = require("./postgres-held-client-env");

const poolApi = () => require("./postgres-held-client-pool");
const judgeApi = () => require("./postgres-held-client-judge");

function argumentEffect(args, index, owner, context, env) {
  if (!Array.isArray(args) || index < 0 || index >= args.length) return { type: "unknown" };
  for (let position = 0; position <= index; position += 1) {
    if (!args[position] || args[position].type === "SpreadElement") return { type: "unknown" };
  }
  return poolApi().receiverEffect(args[index], owner, context, env);
}

function collectLocalEffects(kind, node, fn, context, env, stack, addEffect) {
  const { mergeReleased, resolveDefault } = judgeApi();
  for (const effect of effectsOf(kind.fn, context, env, stack)) {
    const clean = resolveDefault(effect, node, fn, context);
    if (!clean) continue;
    let mapped = clean;
    if (clean.type === "param") {
      mapped = mergeReleased(
        argumentEffect(node.arguments, clean.index, fn, context, env),
        clean.releasedVars,
      );
      if (mapped && clean.defaultGuards?.length) mapped.defaultGuards = clean.defaultGuards;
      if (mapped && clean.uncertain) mapped.uncertain = true;
    }
    if (mapped) addEffect(mapped);
  }
}

function collectTransactionHelper(node, fn, context, env, addEffect) {
  const tx = require("./postgres-held-client-callbacks").transactionCallback(node, context, env);
  if (!tx) return false;
  let found = null;
  for (const arg of node.arguments ?? []) {
    if (!arg || arg === tx.argument || isFunction(unwrapExpression(arg))) continue;
    if (arg.type === "SpreadElement") return true;
    const effect = poolApi().receiverEffect(arg, fn, context, env);
    if (!effect) continue;
    if (effect.type === "unknown") return true;
    if (effect.type === "pool" || effect.type === "param") {
      const same =
        found &&
        found.type === effect.type &&
        found.key === effect.key &&
        found.index === effect.index;
      if (found && !same) return true;
      found = effect;
    }
  }
  if (found) addEffect(found);
  return true;
}

function collectCall(node, fn, context, env, stack, addEffect) {
  const callee = unwrapExpression(node.callee);
  const helper = calleeName(callee);
  if (helper && env.transactionHelpers.has(helper)) {
    if (collectTransactionHelper(node, fn, context, env, addEffect)) return;
  }
  if (callee?.type === "MemberExpression") {
    const method = memberPropertyName(callee);
    const effect = poolApi().receiverEffect(callee.object, fn, context, env);
    if (method !== "query" && method !== "connect") {
      if (method == null && (effect?.type === "pool" || effect?.type === "unknown")) {
        addEffect({ type: "unknown" });
      }
      return;
    }
    if (effect) addEffect({ ...effect, method });
    return;
  }
  if (callee?.type !== "Identifier") return;
  const extracted = identifierCheckout(callee, context, env);
  if (extracted) {
    addEffect(extracted);
    return;
  }
  const kind = classify(callee, context, env, new Set());
  if (kind.kind === "local-function" && kind.fn !== fn) {
    collectLocalEffects(kind, node, fn, context, env, stack, addEffect);
    return;
  }
  if (!env.checkoutHelpers.has(callee.name)) return;
  const argEffects = [];
  for (const arg of node.arguments ?? []) {
    const effect =
      !arg || arg.type === "SpreadElement"
        ? { type: "unknown" }
        : poolApi().receiverEffect(arg, fn, context, env);
    if (effect) argEffects.push(effect);
  }
  for (const effect of argEffects) addEffect(effect);
  if (!argEffects.some((e) => e.type === "pool" || e.type === "param" || e.type === "unknown")) {
    addEffect({ type: "unknown" });
  }
}

function releaseCallTarget(call, context) {
  const callee = unwrapExpression(call?.callee);
  if (callee?.type === "Identifier") {
    const variable = resolveVariable(callee, context);
    const def = variable?.defs.length === 1 ? variable.defs[0] : null;
    const isReleaseBinding =
      def?.type === "Parameter" ||
      (def?.type === "Variable" && def.node?.id?.type === "ObjectPattern");
    return isReleaseBinding && !writtenBesides(variable, callee) ? variable : null;
  }
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "release") return null;
  const object = unwrapExpression(callee.object);
  return object?.type === "Identifier" ? resolveVariable(object, context) : null;
}

function straightRelease(statement, releasedVars, context) {
  if (statement?.type !== "ExpressionStatement") return false;
  const expr = unwrapExpression(statement.expression);
  if (expr?.type !== "CallExpression" || expr.arguments?.length) return false;
  const variable = releaseCallTarget(expr, context);
  if (!variable) return false;
  releasedVars.add(variable);
  return true;
}

function effectsOf(fn, context, env, stack = new Set()) {
  if (!isFunction(fn)) return [];
  if (env.effects.has(fn)) return env.effects.get(fn);
  const contextCache = heldEffectCache(env);
  if (contextCache.has(fn)) return contextCache.get(fn);
  if (stack.has(fn)) {
    env.incomplete ??= new Set();
    for (const frame of stack) env.incomplete.add(frame);
    return [];
  }
  stack.add(fn);
  const prevUsed = env.usedHeldBindings;
  env.usedHeldBindings = false;
  const effects = [];
  const releasedVars = new Set();
  const keys = context.sourceCode?.visitorKeys ?? {};
  const addWith = (rel, defaultIdx) => (effect) => {
    const next = judgeApi().mergeReleased({ ...effect }, rel);
    if (defaultIdx !== undefined) {
      const prev = next.defaultGuards ?? [];
      next.defaultGuards = prev.some((g) => g.index === defaultIdx)
        ? prev
        : [...prev, { index: defaultIdx }];
    }
    effects.push(next);
  };
  const walk = (node, rel, defaultIdx) => {
    if (!node?.type || (isFunction(node) && node !== fn)) return;
    if (node.type === "CallExpression") {
      collectCall(node, fn, context, env, stack, addWith(rel, defaultIdx));
    }
    for (const key of keys[node.type] ?? []) {
      const value = node[key];
      if (Array.isArray(value)) value.forEach((child) => walk(child, rel, defaultIdx));
      else if (value?.type) walk(value, rel, defaultIdx);
    }
  };
  for (let i = 0; i < (fn.params?.length ?? 0); i += 1) {
    const param = fn.params[i];
    if (param?.type === "AssignmentPattern" && param.right) walk(param.right, releasedVars, i);
  }
  if (!fn.generator) {
    if (fn.body?.type === "BlockStatement") {
      let prefix = true;
      for (const stmt of fn.body.body ?? []) {
        if (prefix && straightRelease(stmt, releasedVars, context)) continue;
        prefix = false;
        walk(stmt, releasedVars, undefined);
        if (stmt?.type === "ReturnStatement" || stmt?.type === "ThrowStatement") break;
      }
    } else {
      walk(fn.body, releasedVars, undefined);
    }
  }
  stack.delete(fn);
  const usedHeld = env.usedHeldBindings;
  env.usedHeldBindings = prevUsed || usedHeld;
  const unique = dedupeEffects(effects, env);
  if (env.incomplete?.delete(fn)) return unique;
  (usedHeld ? contextCache : env.effects).set(fn, unique);
  return unique;
}

module.exports = { argumentEffect, effectsOf, releaseCallTarget, straightRelease };
