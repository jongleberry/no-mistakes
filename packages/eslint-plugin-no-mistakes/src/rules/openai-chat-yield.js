"use strict";

const { traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { localCallable } = require("./openai-chat-origin");
const { UNKNOWN, merge, other, unknown } = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

// A generator's elements are its yields, not its return value.
function yieldedOrigin(node, context, modules, seen, classify) {
  const local = localCallable(unwrap(node.callee), context);
  if (local?.kind !== "function" || !local.node.generator) return null;
  if (seen.has(local.node) || local.node.body?.type !== "BlockStatement") return unknown();
  const next = new Set(seen);
  next.add(local.node);
  const values = [];
  let delegated = false;
  traverse(
    context,
    local.node.body,
    (child) => {
      if (child.type !== "YieldExpression") return;
      if (child.delegate) delegated = true;
      else values.push(child.argument || null);
    },
    local.node,
  );
  if (delegated) return unknown();
  if (values.length === 0) return other();
  let acc = null;
  for (const value of values) {
    const origin = value ? classify(value, context, modules, next) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

function returnedElements(node, context, modules, seen, classify, elementOrigin) {
  const local = localCallable(unwrap(node.callee), context);
  if (!local || local.kind !== "function" || local.node.generator) return null;
  if (seen.has(local.node)) return unknown();
  const next = new Set(seen);
  next.add(local.node);
  if (local.node.body?.type !== "BlockStatement") {
    return elementOrigin(local.node.body, context, modules, next, classify);
  }
  const values = [];
  traverse(
    context,
    local.node.body,
    (child) => {
      if (child.type === "ReturnStatement") values.push(child.argument || null);
    },
    local.node,
  );
  if (values.length === 0) return null;
  let acc = null;
  for (const value of values) {
    const origin = value ? elementOrigin(value, context, modules, next, classify) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

module.exports = { returnedElements, yieldedOrigin };
