"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { connectCheckout, writtenBesides } = require("./postgres-held-client-classify");
const { boundClient } = require("./postgres-held-client-checkout");
const {
  asFunction,
  connectCallback,
  issuingPool,
  paramId,
  transactionCallback,
} = require("./postgres-held-client-callbacks");
const {
  NON_CLIENT,
  normal,
  stopped,
  unionMaps,
  unionNormal,
} = require("./postgres-held-client-join");

function addHold(held, special, context) {
  const map = new Map(held.map);
  const bindings = new Map(held.bindings);
  const variable = special.param ? resolveVariable(special.param, context) : null;
  const releaseVariable = special.hold.releaseName
    ? resolveVariable(special.hold.releaseName, context)
    : null;
  const key = variable ?? special.fn;
  map.set(key, {
    name: special.hold.name,
    origin: special.fn,
    poolKey: special.hold.poolKey,
    releaseVariable,
    unknownPool: special.hold.unknownPool,
  });
  if (variable) bindings.set(variable, key);
  return normal(map, bindings);
}

function without(held, key) {
  if (!held.map.has(key)) return held;
  const map = new Map(held.map);
  const bindings = new Map(held.bindings);
  map.delete(key);
  for (const [variable, target] of bindings) {
    if (target === key) bindings.delete(variable);
  }
  return { ...held, map, bindings };
}

function releaseKey(call, held, context) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type === "Identifier") {
    const variable = resolveVariable(callee, context);
    if (variable && writtenBesides(variable, callee)) return null;
    for (const [key, info] of held.map) {
      if (info.releaseVariable && info.releaseVariable === variable) return key;
    }
    return null;
  }
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "release") return null;
  const object = unwrapExpression(callee.object);
  if (object?.type !== "Identifier") return null;
  const variable = resolveVariable(object, context);
  const target = variable ? held.bindings?.get(variable) : null;
  if (target && target !== NON_CLIENT && held.map.has(target)) return target;
  return null;
}

function orphanOwner(map, bindings, variable) {
  const target = bindings.get(variable);
  if (!target || target === NON_CLIENT || target !== variable || !map.has(target)) return;
  const info = map.get(target);
  const orphanKey = info.origin ?? Symbol("held");
  map.set(orphanKey, info);
  map.delete(target);
  for (const [otherVar, otherTarget] of bindings) {
    if (otherTarget === target) bindings.set(otherVar, orphanKey);
  }
}

function bindClient(id, init, held, context, env) {
  const checkout = connectCheckout(init, context, env);
  const bound = checkout ? boundClient(id, checkout, context) : null;
  if (bound) {
    const map = new Map(held.map);
    const bindings = new Map(held.bindings);
    if (id?.type === "Identifier" && bindings.has(bound.key)) {
      orphanOwner(map, bindings, bound.key);
    }
    map.set(bound.key, bound.info);
    if (id?.type === "Identifier") bindings.set(bound.key, bound.key);
    return normal(map, bindings);
  }
  if (id?.type !== "Identifier") return held;
  const variable = resolveVariable(id, context);
  if (!variable) return held;
  const rhs = unwrapExpression(init);
  const rhsBase = rhs?.type === "AwaitExpression" ? unwrapExpression(rhs.argument) : rhs;
  const rhsVar = rhsBase?.type === "Identifier" ? resolveVariable(rhsBase, context) : null;
  const rhsTarget = rhsVar ? held.bindings?.get(rhsVar) : null;
  if (rhsTarget && rhsTarget !== NON_CLIENT && held.map.has(rhsTarget)) {
    const map = new Map(held.map);
    const bindings = new Map(held.bindings);
    orphanOwner(map, bindings, variable);
    bindings.set(variable, bindings.get(rhsVar) ?? rhsTarget);
    return normal(map, bindings);
  }
  const nullishInit =
    !rhs ||
    (rhs.type === "Literal" && rhs.value == null) ||
    (rhs.type === "UnaryExpression" && rhs.operator === "void") ||
    (rhs.type === "Identifier" &&
      rhs.name === "undefined" &&
      !resolveVariable(rhs, context)?.defs.length);
  if (!held.bindings?.has(variable) && (nullishInit || !writtenBesides(variable, id))) {
    return held;
  }
  const map = new Map(held.map);
  const bindings = new Map(held.bindings);
  orphanOwner(map, bindings, variable);
  bindings.set(variable, NON_CLIENT);
  return normal(map, bindings);
}

function judge(call, held, state) {
  if (held.map.size === 0 || held.mode !== "normal") return;
  const previousHeld = state.env.held;
  const previousBindings = state.env.heldBindings;
  state.env.held = held.map;
  state.env.heldBindings = held.bindings;
  try {
    state.onCall(call, held.map);
  } finally {
    state.env.held = previousHeld;
    state.env.heldBindings = previousBindings;
  }
}

module.exports = {
  addHold,
  asFunction,
  bindClient,
  connectCallback,
  issuingPool,
  judge,
  normal,
  paramId,
  releaseKey,
  stopped,
  transactionCallback,
  unionMaps,
  unionNormal,
  without,
};
