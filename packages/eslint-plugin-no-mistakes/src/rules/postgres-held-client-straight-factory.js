"use strict";

const {
  identName,
  importBinding,
  propName,
  unwrap,
} = require("./postgres-held-client-straight-facts");
const {
  holdsForIdentifier,
  matchConfiguredCallee,
} = require("./postgres-held-client-configured-callee");

function matchFactoryCall(init, imports, env, context) {
  if (!env.transactionFactories?.length) return null;
  const awaited = unwrap(init);
  if (awaited?.type !== "AwaitExpression") return null;
  const call = unwrap(awaited.argument);
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  return matchConfiguredCallee(call, env.transactionFactories, imports, context);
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

function directEndIds(call, holds, awaited, ctx) {
  const callee = unwrap(call.callee);
  if (callee?.type !== "MemberExpression" || callee.optional) return null;
  const matched = holdsForIdentifier(holds, callee.object, ctx?.context);
  if (!matched.length) return null;
  const ids = new Set();
  const member = propName(callee);
  if (member === "release") {
    for (const hold of matched) ids.add(hold.id);
    return ids.size ? ids : null;
  }
  if (isSymbolProp(callee, "dispose") || (awaited && isSymbolProp(callee, "asyncDispose"))) {
    for (const hold of matched) {
      if (hold.factory) ids.add(hold.id);
    }
    return ids.size ? ids : null;
  }
  if (awaited && member) {
    for (const hold of matched) {
      if (hold.factory?.endMethods?.has(member)) ids.add(hold.id);
    }
    return ids.size ? ids : null;
  }
  return null;
}

function endHelperIds(call, holds, awaited, ctx) {
  if (!awaited || !ctx?.env.transactionEndHelpers?.length) return null;
  const entry = matchConfiguredCallee(
    call,
    ctx.env.transactionEndHelpers,
    ctx.imports,
    ctx.context,
    { exactRelative: true },
  );
  if (!entry) return null;
  const argIndex = entry.transactionArgument ?? 0;
  const callArgs = call.arguments ?? [];
  if (argIndex >= callArgs.length) return null;
  for (let index = 0; index <= argIndex; index += 1) {
    if (callArgs[index]?.type === "SpreadElement") return null;
  }
  const ids = new Set();
  for (const hold of holdsForIdentifier(holds, callArgs[argIndex], ctx.context)) {
    if (hold.factory || hold.isTx) ids.add(hold.id);
  }
  return ids.size ? ids : null;
}

function matchingEndIds(node, holds, ctx) {
  const value = unwrap(node);
  const expr = value?.type === "ExpressionStatement" ? unwrap(value.expression) : value;
  const awaited = expr?.type === "AwaitExpression";
  const outerCall = awaited ? unwrap(expr.argument) : expr;
  if (!outerCall || outerCall.type !== "CallExpression" || outerCall.optional) return null;
  const args = [];
  let catchesRejection = false;
  let current = outerCall;
  while (current && current.type === "CallExpression" && !current.optional) {
    args.push(...(current.arguments ?? []));
    const directIds = directEndIds(current, holds, awaited, ctx);
    if (directIds) return { ids: directIds, call: outerCall, args, isHelper: false };
    if (!catchesRejection) {
      const helperIds = endHelperIds(current, holds, awaited, ctx);
      if (helperIds) return { ids: helperIds, call: outerCall, args, isHelper: true };
    }
    if (!awaited) return null;
    const callee = unwrap(current.callee);
    if (callee?.type !== "MemberExpression" || callee.optional) return null;
    const method = propName(callee);
    if (!PROMISE_CHAIN_METHODS.has(method)) return null;
    if (
      method === "catch" ||
      (method === "then" &&
        (current.arguments ?? []).some((arg, i) => i >= 1 || arg.type === "SpreadElement"))
    ) {
      catchesRejection = true;
    }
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
  const clientParam =
    firstParam?.type === "Identifier"
      ? firstParam
      : firstParam?.type === "AssignmentPattern" && firstParam.left?.type === "Identifier"
        ? firstParam.left
        : null;
  return { fn, pool, clientName: clientParam ? clientParam.name : "tx", clientParam };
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
