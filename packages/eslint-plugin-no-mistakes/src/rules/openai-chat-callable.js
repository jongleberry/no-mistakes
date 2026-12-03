"use strict";

const { isFunction, unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { MAX_DEPTH } = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function hasLaterWrite(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function singleInit(node, context) {
  return stableVariable(node, context)?.defs[0].node.init ?? null;
}

function localCallable(node, context, seen = new Set(), depth = 0) {
  node = unwrap(node);
  if (isFunction(node)) return { kind: "function", node, depth };
  if (node.type === "ClassExpression") return { kind: "class", node, depth };
  if (node.type !== "Identifier" || seen.has(node) || depth >= MAX_DEPTH) return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (
    (def.type === "FunctionName" || def.type === "ClassName" || isFunction(def.node)) &&
    hasLaterWrite(node, context)
  ) {
    return null;
  }
  if (def.type === "FunctionName") return { kind: "function", node: def.node, depth };
  if (def.type === "ClassName") return { kind: "class", node: def.node, depth };
  const initNode = singleInit(node, context);
  if (!initNode) return null;
  const init = unwrap(initNode);
  if (isFunction(init)) return { kind: "function", node: init, depth };
  if (init?.type === "ClassExpression") return { kind: "class", node: init, depth };
  return init?.type === "Identifier"
    ? localCallable(init, context, new Set(seen).add(node), depth + 1)
    : null;
}

module.exports = { hasLaterWrite, localCallable, singleInit };
