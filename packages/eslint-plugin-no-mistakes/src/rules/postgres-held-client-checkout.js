"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { writtenBesides } = require("./postgres-held-client-classify");

function receiverEffect(node, owner, context, env) {
  return require("./postgres-held-client-pool").receiverEffect(node, owner, context, env);
}

function memberCheckout(member, context, env) {
  if (member?.type !== "MemberExpression") return null;
  const method = memberPropertyName(member);
  if (method === "query" || method === "connect") {
    const effect = receiverEffect(member.object, null, context, env);
    return effect ? { ...effect, method } : null;
  }
  if (method) return null;
  const effect = receiverEffect(member.object, null, context, env);
  if (effect?.type === "pool" || effect?.type === "unknown") return { type: "unknown" };
  return null;
}

function staticPropertyName(property) {
  if (!property || property.type !== "Property" || property.computed) return null;
  if (property.key?.type === "Identifier") return property.key.name;
  if (property.key?.type === "Literal" && typeof property.key.value === "string") {
    return property.key.value;
  }
  return null;
}

function patternHit(pattern, target) {
  if (!pattern || !target) return null;
  if (pattern.type === "Identifier") return pattern === target ? { kind: "id" } : null;
  if (pattern.type === "AssignmentPattern") return patternHit(pattern.left, target);
  if (pattern.type === "ObjectPattern") {
    for (const property of pattern.properties ?? []) {
      if (!property) continue;
      if (property.type === "RestElement") {
        if (patternHit(property.argument, target)) return { kind: "opaque" };
        continue;
      }
      if (property.type !== "Property") continue;
      const hit = patternHit(property.value, target);
      if (!hit) continue;
      if (hit.kind !== "id") return { kind: "opaque" };
      return property.computed
        ? { kind: "dynamic" }
        : { kind: "member", method: staticPropertyName(property) };
    }
    return null;
  }
  if (pattern.type === "ArrayPattern") {
    for (const element of pattern.elements ?? []) {
      if (element && patternHit(element, target)) return { kind: "opaque" };
    }
  }
  return null;
}

function destructureCheckout(definition, context, env) {
  const hit = patternHit(definition.node?.id, definition.name);
  if (!hit || hit.kind !== "member") return { type: "unknown" };
  const init = unwrapExpression(definition.node.init);
  if (!init) return { type: "unknown" };
  if (hit.method === "query" || hit.method === "connect") {
    const effect = receiverEffect(init, null, context, env);
    return effect ? { ...effect, method: hit.method } : null;
  }
  if (!hit.method) {
    const effect = receiverEffect(init, null, context, env);
    if (effect?.type === "pool" || effect?.type === "unknown") return { type: "unknown" };
  }
  return null;
}

function identifierCheckout(id, context, env, seen = new Set()) {
  if (id?.type !== "Identifier") return null;
  const variable = resolveVariable(id, context);
  if (variable && seen.has(variable)) return { type: "unknown" };
  if (variable) seen.add(variable);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (!definition || definition.type !== "Variable") {
    return variable && variable.defs.length !== 1 ? { type: "unknown" } : null;
  }
  if (writtenBesides(variable, id)) {
    const init = unwrapExpression(definition.node?.init);
    if (init?.type === "MemberExpression" || definition.node?.id?.type !== "Identifier") {
      return { type: "unknown" };
    }
    return null;
  }
  if (definition.node?.id?.type !== "Identifier")
    return destructureCheckout(definition, context, env);
  const init = unwrapExpression(definition.node.init);
  if (init?.type === "MemberExpression") return memberCheckout(init, context, env);
  if (init?.type === "Identifier") return identifierCheckout(init, context, env, seen);
  return null;
}

function boundClient(id, checkout, context) {
  const info = {
    name: id?.type === "Identifier" ? id.name : "client",
    origin: checkout.origin ?? null,
    poolKey: checkout.poolKey,
    unknownPool: checkout.unknownPool,
  };
  if (id?.type === "Identifier") {
    const variable = resolveVariable(id, context);
    return variable ? { key: variable, info } : null;
  }
  if (id?.type !== "ObjectPattern") return null;
  for (const property of id.properties ?? []) {
    if (staticPropertyName(property) !== "release") continue;
    let value = property.value;
    if (value?.type === "AssignmentPattern") value = value.left;
    if (value?.type === "Identifier") info.releaseVariable = resolveVariable(value, context);
  }
  return { key: id, info };
}

function returnsCheckout(fn, origin, context, env, connectCheckout) {
  const stack = (env.checkoutStack ??= new Set());
  if (!isFunction(fn) || fn.generator || stack.has(fn)) return null;
  stack.add(fn);
  const prev = env.paramExprs;
  const { bindParamExprs } = require("./postgres-held-client-callbacks");
  env.paramExprs = bindParamExprs(fn, origin?.arguments, prev, context);
  try {
    if (fn.body && fn.body.type !== "BlockStatement") return connectCheckout(fn.body, context, env);
    const body = fn.body?.body ?? [];
    if (body.length === 1 && body[0]?.type === "ReturnStatement") {
      return connectCheckout(body[0].argument, context, env);
    }
    let hasConnect = false;
    const keys = context.sourceCode?.visitorKeys ?? {};
    const scan = (node) => {
      if (!node || hasConnect || (isFunction(node) && node !== fn)) return;
      if (node.type === "CallExpression" && connectCheckout(node, context, env)) hasConnect = true;
      for (const key of keys[node.type] ?? []) {
        const value = node[key];
        if (Array.isArray(value)) value.forEach(scan);
        else if (value?.type) scan(value);
      }
    };
    scan(fn.body);
    return hasConnect ? { origin, poolKey: null, unknownPool: true } : null;
  } finally {
    env.paramExprs = prev;
    stack.delete(fn);
  }
}

function isNullishOptionalCall(call, held, context, env) {
  const callee = unwrapExpression(call?.callee);
  if (callee?.type !== "MemberExpression" || (!call.optional && !callee.optional)) return false;
  if (memberPropertyName(callee) !== "query") return false;
  const object = unwrapExpression(callee.object);
  if (object?.type !== "Identifier") return false;
  const variable = resolveVariable(object, context);
  if (!variable || held.bindings?.has(variable) || variable.defs.length !== 1) return false;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier" || def.node.init) {
    return false;
  }
  const loopType = def.node.parent?.parent?.type;
  if (loopType === "ForOfStatement" || loopType === "ForInStatement") return false;
  const { connectCheckout } = require("./postgres-held-client-classify");
  let hasCheckout = false;
  for (const ref of variable.references) {
    if (!ref.isWrite() || ref.init) continue;
    const assign = ref.identifier?.parent;
    if (
      assign?.type !== "AssignmentExpression" ||
      assign.operator !== "=" ||
      assign.left !== ref.identifier
    ) {
      return false;
    }
    const checkout = connectCheckout(assign.right, context, env);
    if (!checkout || checkout.unknownPool) return false;
    hasCheckout = true;
  }
  return hasCheckout;
}

module.exports = {
  boundClient,
  identifierCheckout,
  isNullishOptionalCall,
  memberCheckout,
  returnsCheckout,
  staticPropertyName,
};
