"use strict";

const path = require("node:path");
const {
  holdByName,
  identName,
  importBinding,
  propName,
  unwrap,
} = require("./postgres-held-client-straight-facts");

const SCRIPT_EXTENSIONS = /\.(?:[cm]?[tj]sx?)$/;

function stripExt(value) {
  return value.replace(SCRIPT_EXTENSIONS, "").replace(/\/index$/, "");
}

function normalizePosix(value) {
  return String(value || "").replace(/\\/g, "/");
}

function matchesModule(specifier, configured, filename) {
  if (!specifier || !configured) return false;
  if (specifier === configured) return true;
  const cleanConfigured = configured.replace(/^\.\//, "");
  if (specifier.startsWith("./") || specifier.startsWith("../")) {
    if (!filename) return stripExt(specifier.replace(/^\.\//, "")) === stripExt(cleanConfigured);
    const dir = path.posix.dirname(normalizePosix(filename));
    const resolved = stripExt(path.posix.normalize(path.posix.join(dir, specifier)));
    const target = stripExt(cleanConfigured);
    return resolved === target || resolved.endsWith(`/${target}`);
  }
  return false;
}

function matchFactoryCall(init, imports, env, context) {
  if (!env.transactionFactories?.length) return null;
  const awaited = unwrap(init);
  if (awaited?.type !== "AwaitExpression") return null;
  const call = unwrap(awaited.argument);
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  const callee = unwrap(call.callee);
  let source = null;
  let exported = null;
  if (callee?.type === "Identifier") {
    const binding = importBinding(callee, imports, context);
    if (!binding) return null;
    source = binding.source;
    exported = binding.imported;
  } else if (callee?.type === "MemberExpression" && !callee.optional) {
    const member = propName(callee);
    const binding = importBinding(callee.object, imports, context);
    if (!member || !binding || (binding.kind !== "namespace" && binding.kind !== "default")) {
      return null;
    }
    source = binding.source;
    exported = member;
  } else {
    return null;
  }
  return (
    env.transactionFactories.find(
      (entry) => entry.export === exported && matchesModule(source, entry.module, context.filename),
    ) ?? null
  );
}

function matchCheckoutHelperCall(init, localPools, imports, locals, env, context, external) {
  if (!external || !env.checkoutHelpers?.size) return null;
  const awaited = unwrap(init);
  if (awaited?.type !== "AwaitExpression") return null;
  const call = unwrap(awaited.argument);
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  const name = identName(call.callee);
  if (!name || !env.checkoutHelpers.has(name) || locals.has(name)) return null;
  let pool = null;
  for (const arg of call.arguments ?? []) {
    const argName = identName(arg);
    if (!argName) continue;
    if (localPools.has(argName) || importBinding(arg, imports, context)) {
      pool = argName;
      break;
    }
  }
  return { pool };
}

function isSymbolProp(member, symName) {
  if (!member?.computed || member.optional) return false;
  const prop = unwrap(member.property);
  return (
    prop?.type === "MemberExpression" &&
    !prop.optional &&
    identName(prop.object) === "Symbol" &&
    propName(prop) === symName
  );
}

const PROMISE_CHAIN_METHODS = new Set(["then", "catch", "finally"]);

function directEndIds(call, holds, awaited) {
  const callee = unwrap(call.callee);
  if (callee?.type !== "MemberExpression" || callee.optional) return null;
  const receiver = identName(callee.object);
  if (!receiver) return null;
  const ids = new Set();
  const member = propName(callee);
  if (member === "release") {
    const hold = holdByName(holds, receiver);
    if (hold) ids.add(hold.id);
    return ids.size ? ids : null;
  }
  if (isSymbolProp(callee, "dispose") || (awaited && isSymbolProp(callee, "asyncDispose"))) {
    for (const hold of holds) {
      if (hold.name === receiver && hold.factory) ids.add(hold.id);
    }
    return ids.size ? ids : null;
  }
  if (awaited && member) {
    for (const hold of holds) {
      if (hold.name === receiver && hold.factory?.endMethods?.has(member)) ids.add(hold.id);
    }
    return ids.size ? ids : null;
  }
  return null;
}

function matchingEndIds(node, holds) {
  const value = unwrap(node);
  const expr = value?.type === "ExpressionStatement" ? unwrap(value.expression) : value;
  const awaited = expr?.type === "AwaitExpression";
  const outerCall = awaited ? unwrap(expr.argument) : expr;
  if (!outerCall || outerCall.type !== "CallExpression" || outerCall.optional) return null;
  const args = [];
  let current = outerCall;
  while (current && current.type === "CallExpression" && !current.optional) {
    args.push(...(current.arguments ?? []));
    const ids = directEndIds(current, holds, awaited);
    if (ids) return { ids, call: outerCall, args };
    if (!awaited) return null;
    const callee = unwrap(current.callee);
    if (callee?.type !== "MemberExpression" || callee.optional) return null;
    if (!PROMISE_CHAIN_METHODS.has(propName(callee))) return null;
    current = unwrap(callee.object);
  }
  return null;
}

function dropHoldIds(holds, ids) {
  for (let index = holds.length - 1; index >= 0; index -= 1) {
    if (ids.has(holds[index].id)) holds.splice(index, 1);
  }
}

function matchTransactionHelperCall(call, localPools, env) {
  if (!env.transactionHelpers?.size || call.optional) return null;
  const name = identName(call.callee);
  if (!name || !env.transactionHelpers.has(name)) return null;
  let fn = null;
  let pool = null;
  for (const arg of call.arguments ?? []) {
    const unwrapped = unwrap(arg);
    if (!unwrapped) continue;
    if (unwrapped.type === "ArrowFunctionExpression" || unwrapped.type === "FunctionExpression") {
      fn = unwrapped;
    } else if (!pool) {
      const argName = identName(unwrapped);
      if (argName && localPools.has(argName)) pool = argName;
    }
  }
  if (!fn) return null;
  const firstParam = fn.params?.[0];
  const clientName =
    firstParam?.type === "Identifier"
      ? firstParam.name
      : firstParam?.type === "AssignmentPattern" && firstParam.left?.type === "Identifier"
        ? firstParam.left.name
        : "tx";
  return { fn, pool, clientName };
}

function unionFactoryHolds(left, right) {
  const out = left.map((hold) => ({ ...hold }));
  for (const hold of right) {
    if (!out.some((existing) => existing.id === hold.id && existing.name === hold.name)) {
      out.push({ ...hold });
    }
  }
  return out;
}

function factoryHoldsOnly(holds) {
  return holds.filter((hold) => hold.factory || hold.isTx).map((hold) => ({ ...hold }));
}

module.exports = {
  dropHoldIds,
  factoryHoldsOnly,
  matchCheckoutHelperCall,
  matchFactoryCall,
  matchTransactionHelperCall,
  matchingEndIds,
  unionFactoryHolds,
};
