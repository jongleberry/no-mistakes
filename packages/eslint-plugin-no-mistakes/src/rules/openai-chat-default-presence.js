"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { MAX_DEPTH, SDK, UNKNOWN } = require("./openai-chat-path");

const UNDEFINED = 1;
const NULL = 2;
const NON_NULLISH = 4;
const POSSIBLE_VALUES = UNDEFINED | NULL | NON_NULLISH;
const UNRESOLVED = 0;

const DEFINED_TYPES = new Set([
  "ArrayExpression",
  "ArrowFunctionExpression",
  "BinaryExpression",
  "ClassExpression",
  "FunctionExpression",
  "NewExpression",
  "ObjectExpression",
  "TemplateLiteral",
  "UpdateExpression",
]);

function possibleValues(presence) {
  return presence || POSSIBLE_VALUES;
}

function valuePresence(node, context, seen, depth) {
  if (node === "unresolved") return POSSIBLE_VALUES;
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node)) return UNRESOLVED;
  if (depth >= MAX_DEPTH) return POSSIBLE_VALUES;
  if (node.type === "Literal") return node.value === null ? NULL : NON_NULLISH;
  if (DEFINED_TYPES.has(node.type)) return NON_NULLISH;
  if (node.type === "UnaryExpression") return node.operator === "void" ? UNDEFINED : NON_NULLISH;
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const conditional = node.type === "ConditionalExpression";
    const left = valuePresence(conditional ? node.consequent : node.left, context, seen, depth + 1);
    if (node.operator === "??" && left === NON_NULLISH) return left;
    const right = valuePresence(
      conditional ? node.alternate : node.right,
      context,
      seen,
      depth + 1,
    );
    if (node.operator === "??") {
      return (possibleValues(left) & NON_NULLISH) | possibleValues(right);
    }
    return left === right ? left : possibleValues(left) | possibleValues(right);
  }
  if (node.type !== "Identifier") return UNRESOLVED;
  const variable = resolveVariable(node, context);
  if (node.name === "undefined" && !variable?.defs.length) return UNDEFINED;
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return UNRESOLVED;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return UNRESOLVED;
  return valuePresence(def.node.init, context, new Set(seen).add(node), depth + 1);
}

function defaultPresence(node, context) {
  const presence = valuePresence(node, context, new Set(), 0);
  if (node === null || presence === UNDEFINED) return "unknown";
  if (presence === UNRESOLVED) return "uncertain";
  return (presence & UNDEFINED) === 0 ? "defined" : "uncertain";
}

function nullishOperand(node, context) {
  if (node.operator !== "??") return null;
  const left = valuePresence(node.left, context, new Set(), 0);
  if (left === NON_NULLISH) return node.left;
  if (left !== UNRESOLVED && (left & NON_NULLISH) === 0) return node.right;
  return null;
}

function nullishOperands(node, context) {
  const selected = nullishOperand(node, context);
  return selected ? [selected] : [node.left, node.right];
}

function isUndefinedSlot(value, context) {
  if (value === null) return true;
  const node = value ? unwrapSequence(unwrapExpression(value)) : null;
  if (!node) return false;
  if (node.type === "UnaryExpression") return node.operator === "void";
  if (node.type !== "Identifier" || node.name !== "undefined") return false;
  const variable = resolveVariable(node, context);
  return !variable?.defs.some((def) => def.type && def.type !== "ImplicitGlobalVariable");
}

function markSlotDefault(element, rows, read, { context, defaultStates }) {
  if (element.type !== "AssignmentPattern") return;
  let presence;
  for (const row of rows) {
    if (row === null) continue;
    const value = read(row);
    const current = defaultPresence(value, context);
    const state = current === "unknown" ? "missing" : current;
    presence = !presence || presence === state ? state : "uncertain";
    if (presence === "uncertain") break;
  }
  if (presence === "missing") defaultStates.delete(element);
  else if (presence) defaultStates.set(element, presence);
}

function recordPropertyDefault(node, traced, tools) {
  if (node.type !== "AssignmentPattern") return;
  const presence = traced?.presence ?? defaultPresence(traced?.source ?? null, tools.context);
  if (presence !== "unknown") tools.defaultStates.set(node, presence);
  else if (tools.trackMissingDefaults)
    tools.defaultStates.set(node, !traced || traced.source ? "missing" : "uncertain");
}

function uncertainDefaultTools(tools) {
  return {
    ...tools,
    emit(node, kind, status) {
      tools.emit(node, kind, status === SDK ? UNKNOWN : status);
    },
  };
}

module.exports = {
  defaultPresence,
  isUndefinedSlot,
  markSlotDefault,
  nullishOperand,
  nullishOperands,
  recordPropertyDefault,
  uncertainDefaultTools,
};
