"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const {
  calleeName,
  classify,
  connectCheckout,
  writtenBesides,
} = require("./postgres-held-client-classify");

function normal(map) {
  return { map, mode: "normal" };
}

function stopped(map, mode) {
  return { map, mode };
}

function unionMaps(states) {
  const map = new Map();
  for (const state of states) {
    if (!state) continue;
    for (const [key, value] of state.map) map.set(key, value);
  }
  return map;
}

function unionNormal(states, fallback) {
  const live = states.filter((state) => state?.mode === "normal");
  if (live.length > 0) return normal(unionMaps(live));
  const present = states.length ? states : [fallback];
  for (const mode of ["break", "continue"]) {
    const matched = present.filter((state) => state?.mode === mode);
    if (matched.length > 0) return stopped(unionMaps(matched), mode);
  }
  return stopped(unionMaps(present), "return");
}

function paramId(param) {
  if (param?.type === "TSParameterProperty") return paramId(param.parameter);
  if (param?.type === "Identifier") return param;
  if (param?.type === "AssignmentPattern" && param.left?.type === "Identifier") return param.left;
  return null;
}

function asFunction(node, context, env) {
  const expression = unwrapExpression(node);
  if (isFunction(expression)) return expression;
  if (expression?.type !== "Identifier") return null;
  const kind = classify(expression, context, env, new Set());
  return kind.kind === "local-function" ? kind.fn : null;
}

function issuingPool(args, callbackNode, context, env) {
  let key = null;
  for (const arg of args ?? []) {
    if (!arg || arg === callbackNode || isFunction(unwrapExpression(arg))) continue;
    const kind = classify(arg, context, env, new Set());
    if (kind.kind !== "pool") continue;
    const next = kind.key ?? kind.variable;
    if (key && key !== next) return null;
    key = next;
  }
  return key;
}

function transactionCallback(call, context, env) {
  if (env.transactionHelpers.size === 0) return null;
  const name = calleeName(call.callee);
  if (!name || !env.transactionHelpers.has(name)) return null;
  let argument = null;
  let fn = null;
  for (const arg of call.arguments ?? []) {
    const found = asFunction(arg, context, env);
    if (found) {
      argument = arg;
      fn = found;
    }
  }
  if (!fn) return null;
  const param = paramId(fn.params?.[0]);
  const poolKey = issuingPool(call.arguments, argument, context, env);
  return {
    argument,
    fn,
    hold: { poolKey, unknownPool: poolKey == null, name: param?.name ?? "tx" },
    param,
  };
}

function connectCallback(call, context, env) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "connect") return null;
  let argument = null;
  let fn = null;
  for (const arg of call.arguments ?? []) {
    const found = asFunction(arg, context, env);
    if (found) {
      argument = arg;
      fn = found;
    }
  }
  if (!fn) return null;
  const receiver = classify(callee.object, context, env, new Set());
  if (receiver.kind !== "pool" && receiver.kind !== "unknown") return null;
  const client = paramId(fn.params?.[1]);
  const release = paramId(fn.params?.[2]);
  return {
    argument,
    fn,
    hold: {
      poolKey: receiver.kind === "pool" ? (receiver.key ?? receiver.variable) : null,
      unknownPool: receiver.kind !== "pool",
      name: client?.name ?? "client",
      releaseName: release,
    },
    param: client,
  };
}

function addHold(held, special, context) {
  const map = new Map(held.map);
  const variable = special.param ? resolveVariable(special.param, context) : null;
  const releaseVariable = special.hold.releaseName
    ? resolveVariable(special.hold.releaseName, context)
    : null;
  map.set(variable ?? special.fn, {
    name: special.hold.name,
    poolKey: special.hold.poolKey,
    releaseVariable,
    unknownPool: special.hold.unknownPool,
  });
  return normal(map);
}

function without(held, key) {
  if (!held.map.has(key)) return held;
  const map = new Map(held.map);
  map.delete(key);
  return { map, mode: held.mode };
}

function releaseKey(call, held, context) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type === "Identifier") {
    const variable = resolveVariable(callee, context);
    for (const [key, info] of held.map) {
      if (info.releaseVariable && info.releaseVariable === variable) return key;
    }
    return null;
  }
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "release") return null;
  const object = unwrapExpression(callee.object);
  if (object?.type !== "Identifier") return null;
  let currentId = object;
  const seen = new Set();
  while (currentId?.type === "Identifier") {
    const variable = resolveVariable(currentId, context);
    if (!variable || seen.has(variable)) return null;
    if (held.map.has(variable)) return variable;
    seen.add(variable);
    if (writtenBesides(variable, currentId)) return null;
    const definition = variable.defs?.length === 1 ? variable.defs[0] : null;
    const init = unwrapExpression(definition?.node?.init);
    if (definition?.type !== "Variable" || init?.type !== "Identifier") return null;
    currentId = init;
  }
  return null;
}

function bindClient(id, init, held, context, env) {
  if (id?.type !== "Identifier") return held;
  const checkout = connectCheckout(init, context, env);
  if (!checkout) return held;
  const variable = resolveVariable(id, context);
  if (!variable) return held;
  const map = new Map(held.map);
  map.set(variable, {
    name: id.name,
    poolKey: checkout.poolKey,
    unknownPool: checkout.unknownPool,
  });
  return normal(map);
}

function judge(call, held, state) {
  if (held.map.size === 0 || held.mode !== "normal") return;
  const previous = state.env.held;
  state.env.held = held.map;
  try {
    state.onCall(call, held.map);
  } finally {
    state.env.held = previous;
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
