"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { MAX_DEPTH } = require("./openai-chat-path");

const DEFINED_TYPES = new Set([
  "ArrayExpression",
  "ArrowFunctionExpression",
  "BinaryExpression",
  "ClassExpression",
  "FunctionExpression",
  "Literal",
  "NewExpression",
  "ObjectExpression",
  "TemplateLiteral",
  "UpdateExpression",
]);

function defaultPresence(node, context, seen = new Set(), depth = 0) {
  if (node === "unresolved") return "uncertain";
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node)) return "unknown";
  if (depth >= MAX_DEPTH) return "uncertain";
  if (DEFINED_TYPES.has(node.type)) return "defined";
  if (node.type === "UnaryExpression" && node.operator !== "void") return "defined";
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const conditional = node.type === "ConditionalExpression";
    const left = defaultPresence(
      conditional ? node.consequent : node.left,
      context,
      seen,
      depth + 1,
    );
    const right = defaultPresence(
      conditional ? node.alternate : node.right,
      context,
      seen,
      depth + 1,
    );
    return left === right ? left : "uncertain";
  }
  if (node.type !== "Identifier") return "unknown";
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return "unknown";
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return "unknown";
  return defaultPresence(def.node.init, context, new Set(seen).add(node), depth + 1);
}

module.exports = { defaultPresence };
