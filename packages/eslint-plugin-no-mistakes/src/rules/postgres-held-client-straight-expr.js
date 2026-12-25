"use strict";

const {
  dropHold,
  holdByName,
  identName,
  propName,
  releaseName,
  unwrap,
} = require("./postgres-held-client-straight-facts");
const {
  dropHoldIds,
  matchTransactionHelperCall,
  matchingEndIds,
} = require("./postgres-held-client-straight-factory");
const { externalCall, isLocalExternalCall } = require("./postgres-held-client-straight-helpers");

function scanExpr(node, holds, pools, ctx) {
  let uncertain = false;
  const walk = (value, awaitDepth) => {
    const current = unwrap(value);
    if (!current || uncertain) return;
    if (current.type === "ConditionalExpression" || current.type === "LogicalExpression") {
      uncertain = true;
      return;
    }
    if (current.type === "AwaitExpression") {
      const ended = matchingEndIds(current, holds, ctx);
      if (ended) {
        for (const arg of ended.args) walk(arg, awaitDepth);
        dropHoldIds(holds, ended.ids);
        return;
      }
      walk(current.argument, awaitDepth + 1);
      return;
    }
    if (current.type === "CallExpression") {
      const tx = matchTransactionHelperCall(current, pools, ctx.env);
      if (tx) {
        for (const arg of current.arguments ?? []) {
          if (unwrap(arg) !== tx.fn) walk(arg, awaitDepth);
        }
        ctx.scanTxCallback(tx, pools);
        return;
      }
      for (const arg of current.arguments ?? []) walk(arg, awaitDepth);
      const ended = matchingEndIds(current, holds, ctx);
      if (ended) {
        dropHoldIds(holds, ended.ids);
        return;
      }
      const released = releaseName(current);
      if (released) dropHold(holds, released);
      if (!released && !knownCall(current, holds, pools, ctx, awaitDepth)) uncertain = true;
      return;
    }
    if (
      current.type === "FunctionExpression" ||
      current.type === "ArrowFunctionExpression" ||
      current.type === "FunctionDeclaration" ||
      current.type === "ClassDeclaration" ||
      current.type === "ClassExpression"
    ) {
      return;
    }
    for (const key of Object.keys(current)) {
      if (key === "parent" || key === "loc" || key === "range" || key === "typeAnnotation") {
        continue;
      }
      const child = current[key];
      if (Array.isArray(child)) child.forEach((item) => walk(item, awaitDepth));
      else if (child && child.type) walk(child, awaitDepth);
    }
  };
  walk(node, 0);
  return uncertain;
}

function knownCall(call, holds, pools, ctx, awaitDepth) {
  const callee = unwrap(call.callee);
  const member = propName(callee);
  const object = identName(callee?.object);
  const heldPool = object && holds.find((hold) => hold.pool === object);
  if ((member === "query" || member === "connect") && pools.has(object)) {
    if (!ctx.external && heldPool) {
      ctx.hits.push({ node: call, client: heldPool.name, name: member });
    }
    return true;
  }
  if (member && holdByName(holds, object)) return true;
  const called = identName(callee);
  const directTx = called && holdByName(holds, called);
  if (directTx && (directTx.factory || directTx.isTx)) return true;
  if (!ctx.external && called && ctx.env.checkoutHelpers.has(called)) {
    const passed = (call.arguments ?? [])
      .map((arg) => identName(arg))
      .find((name) => pools.has(name));
    const held = passed && holds.find((hold) => hold.pool === passed);
    if (held) ctx.hits.push({ node: call, client: held.name, name: called });
    return true;
  }
  if (ctx.external && awaitDepth > 0 && holds.length) {
    if (externalCall(call, callee, ctx)) {
      ctx.hits.push({ node: call, client: holds[0].name, name: called || member || "call" });
      return true;
    }
    const txHold = holds.find((hold) => hold.factory || hold.isTx);
    if (txHold && isLocalExternalCall(callee, ctx)) {
      ctx.hits.push({ node: call, client: txHold.name, name: callee.name });
      return true;
    }
  }
  return false;
}

const BARRIER = new Set([
  "BlockStatement",
  "IfStatement",
  "SwitchStatement",
  "TryStatement",
  "WhileStatement",
  "DoWhileStatement",
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "LabeledStatement",
  "WithStatement",
]);

const PRESERVE_TX_BARRIER = new Set([
  "SwitchStatement",
  "WhileStatement",
  "DoWhileStatement",
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "LabeledStatement",
]);

function dropEndedInSubtree(node, holds, ctx) {
  if (!holds.length) return;
  const visit = (value) => {
    if (!value || typeof value !== "object" || !holds.length) return;
    if (
      value.type === "FunctionDeclaration" ||
      value.type === "FunctionExpression" ||
      value.type === "ArrowFunctionExpression" ||
      value.type === "ClassDeclaration" ||
      value.type === "ClassExpression"
    ) {
      return;
    }
    if (value.type === "AwaitExpression" || value.type === "CallExpression") {
      const ended = matchingEndIds(value, holds, ctx);
      if (ended) dropHoldIds(holds, ended.ids);
    }
    for (const key of Object.keys(value)) {
      if (key === "parent" || key === "loc" || key === "range" || key === "typeAnnotation") {
        continue;
      }
      const child = value[key];
      if (Array.isArray(child)) child.forEach(visit);
      else if (child && child.type) visit(child);
    }
  };
  visit(node);
}

function hasFactoryFlow(holds, ctx) {
  return (
    holds.some((h) => h.factory || h.isTx) ||
    (holds.length === 0 &&
      (ctx.env.transactionFactories?.length > 0 || ctx.env.transactionHelpers?.size > 0))
  );
}

function stripScoped(list, scopeId) {
  for (let i = list.length - 1; i >= 0; i -= 1) {
    if (list[i].scopeId === scopeId) list.splice(i, 1);
  }
}

module.exports = {
  BARRIER,
  PRESERVE_TX_BARRIER,
  dropEndedInSubtree,
  hasFactoryFlow,
  scanExpr,
  stripScoped,
};
