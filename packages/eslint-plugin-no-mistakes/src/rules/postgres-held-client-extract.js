"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { classify, writtenBesides } = require("./postgres-held-client-classify");
const { identifierCheckout } = require("./postgres-held-client-checkout");

function poolApi() {
  return require("./postgres-held-client-pool");
}

function judgeApi() {
  return require("./postgres-held-client-judge");
}

function argumentEffect(args, index, owner, context, env) {
  if (!Array.isArray(args) || index < 0 || index >= args.length) return { type: "unknown" };
  for (let position = 0; position <= index; position += 1) {
    if (!args[position] || args[position].type === "SpreadElement") return { type: "unknown" };
  }
  return poolApi().receiverEffect(args[index], owner, context, env);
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
    const sig = `${effect.type}:${keyId(effect.key, env)}:${effect.index ?? ""}:${effect.method ?? ""}:${effect.defaultFor ?? ""}:${rel}`;
    if (seen.has(sig)) continue;
    seen.add(sig);
    unique.push(effect);
  }
  return unique;
}

function collectLocalEffects(kind, node, fn, context, env, stack, addEffect) {
  const { defaultExecuted, mergeReleased } = judgeApi();
  for (const effect of effectsOf(kind.fn, context, env, stack)) {
    let clean = effect;
    if (effect.defaultFor !== undefined) {
      const defState = defaultExecuted(effect.defaultFor, node.arguments, context);
      if (defState === false) continue;
      if (defState === "spread") {
        addEffect(mergeReleased({ type: "unknown" }, effect.releasedVars));
        continue;
      }
      clean = { ...effect };
      delete clean.defaultFor;
    }
    const mapped =
      clean.type === "param"
        ? mergeReleased(
            argumentEffect(node.arguments, clean.index, fn, context, env),
            clean.releasedVars,
          )
        : clean;
    if (mapped) addEffect(mapped);
  }
}

function collectCall(node, fn, context, env, stack, addEffect) {
  const callee = unwrapExpression(node.callee);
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
  const addWith = (rel, defaultFor) => (effect) => {
    const next = judgeApi().mergeReleased({ ...effect }, rel);
    if (defaultFor !== undefined) next.defaultFor = defaultFor;
    effects.push(next);
  };
  const walk = (node, rel, defaultFor) => {
    if (!node?.type || (isFunction(node) && node !== fn)) return;
    if (node.type === "CallExpression") {
      collectCall(node, fn, context, env, stack, addWith(rel, defaultFor));
    }
    for (const key of keys[node.type] ?? []) {
      const value = node[key];
      if (Array.isArray(value)) value.forEach((child) => walk(child, rel, defaultFor));
      else if (value?.type) walk(value, rel, defaultFor);
    }
  };
  for (let i = 0; i < (fn.params?.length ?? 0); i += 1) {
    const param = fn.params[i];
    if (param?.type === "AssignmentPattern" && param.right) walk(param.right, releasedVars, i);
  }
  if (fn.body?.type === "BlockStatement") {
    let prefix = true;
    for (const stmt of fn.body.body ?? []) {
      if (prefix && straightRelease(stmt, releasedVars, context)) continue;
      prefix = false;
      walk(stmt, releasedVars, undefined);
    }
  } else {
    walk(fn.body, releasedVars, undefined);
  }
  stack.delete(fn);
  const usedHeld = env.usedHeldBindings;
  env.usedHeldBindings = prevUsed || usedHeld;
  const unique = dedupeEffects(effects, env);
  if (env.incomplete?.delete(fn) || usedHeld) return unique;
  env.effects.set(fn, unique);
  return unique;
}

module.exports = { argumentEffect, effectsOf, releaseCallTarget, straightRelease };
