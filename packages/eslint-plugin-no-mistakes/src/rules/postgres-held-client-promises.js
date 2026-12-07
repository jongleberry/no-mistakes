"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveRuntimeVariable, resolveVariable } = require("./async-target-bindings");

const COMBINATORS = new Set(["all", "allSettled", "any", "race"]);
const LOOPS = new Set([
  "DoWhileStatement",
  "ForInStatement",
  "ForOfStatement",
  "ForStatement",
  "WhileStatement",
]);
const THEN_METHODS = new Set(["catch", "finally", "then"]);

function globalPromise(node, context) {
  if (node?.type !== "Identifier" || node.name !== "Promise") return false;
  const variable = resolveRuntimeVariable(node, context);
  if (!variable || variable.defs.length === 0) return true;
  return variable.defs.every((definition) => definition.type === "ImplicitGlobalVariable");
}

function nodePos(node) {
  return node?.range?.[0] ?? node?.start ?? null;
}

function enclosingFunction(node, parents) {
  let current = parents?.get(node) ?? node?.parent;
  while (current && !isFunction(current)) {
    current = parents?.get(current) ?? current.parent;
  }
  return current ?? null;
}

function enclosingLoop(node, parents) {
  let current = parents?.get(node) ?? node?.parent;
  while (current && !isFunction(current)) {
    if (LOOPS.has(current.type)) return current;
    current = parents?.get(current) ?? current.parent;
  }
  return null;
}

function combinatorCall(array, parents, transparent, discardsValue) {
  let current = array;
  const seen = new Set();
  let parent = parents.get(current);
  while (parent && !seen.has(current) && transparent.has(parent.type)) {
    if (discardsValue(parent, current)) return null;
    seen.add(current);
    current = parent;
    parent = parents.get(current);
  }
  if (parent?.type === "CallExpression" && parent.arguments?.includes(current)) return parent;
  return null;
}

function isPromiseCombinatorCall(call, context) {
  const callee = unwrapExpression(call?.callee);
  if (callee?.type !== "MemberExpression" || !COMBINATORS.has(memberPropertyName(callee))) {
    return false;
  }
  return globalPromise(unwrapExpression(callee.object), context);
}

function combinatorCalls(call, context) {
  if (!isPromiseCombinatorCall(call, context)) return null;
  const array = unwrapExpression(call.arguments?.[0]);
  if (array?.type !== "ArrayExpression") return null;
  const found = [];
  for (const element of array.elements ?? []) {
    const expr = unwrapExpression(element);
    if (expr?.type === "CallExpression") found.push(expr);
  }
  return found;
}

function peelPromiseChain(expr) {
  let node = unwrapExpression(expr);
  while (node?.type === "CallExpression") {
    const callee = unwrapExpression(node.callee);
    if (
      callee?.type !== "MemberExpression" ||
      !THEN_METHODS.has(memberPropertyName(callee)) ||
      !callee.object
    ) {
      break;
    }
    node = unwrapExpression(callee.object);
  }
  return node;
}

function unwrapPromiseInit(expr, context) {
  const node = peelPromiseChain(expr);
  if (node?.type !== "CallExpression") return [];
  const combinator = combinatorCalls(node, context);
  if (!combinator) return [node];
  const calls = [];
  for (const element of combinator) calls.push(...unwrapPromiseInit(element, context));
  return calls;
}

function dominatesInBlock(assign, awaitNode, parents) {
  const parentOf = (node) => parents?.get(node) ?? node?.parent;
  const stmt = parentOf(assign);
  if (stmt?.type !== "ExpressionStatement") return false;
  const block = parentOf(stmt);
  const list = Array.isArray(block?.body)
    ? block.body
    : block?.type === "SwitchCase" && Array.isArray(block.consequent)
      ? block.consequent
      : null;
  if (!list) return false;
  const writeIndex = list.indexOf(stmt);
  if (writeIndex < 0) return false;
  let current = awaitNode;
  while (current) {
    const parent = parentOf(current);
    if (!parent || isFunction(parent)) return false;
    if (parent === block) return list.indexOf(current) > writeIndex;
    current = parent;
  }
  return false;
}

function isWriteAfter(ref, awaitPos, awaitFn, inLoop, parents) {
  if (inLoop || enclosingFunction(ref.identifier, parents) !== awaitFn) return false;
  const writePos = nodePos(ref.identifier);
  return awaitPos != null && writePos != null && writePos > awaitPos;
}

function storedPromiseTargets(awaitNode, context, parents) {
  const arg = unwrapExpression(awaitNode?.argument);
  if (arg?.type !== "Identifier") return null;
  const variable = resolveVariable(arg, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  const awaitPos = nodePos(awaitNode);
  const awaitFn = enclosingFunction(awaitNode, parents);
  const inLoop = Boolean(enclosingLoop(awaitNode, parents));
  const priorWrites = variable.references.filter(
    (ref) =>
      ref.isWrite() &&
      !ref.init &&
      ref.identifier !== arg &&
      !isWriteAfter(ref, awaitPos, awaitFn, inLoop, parents),
  );
  const defPos = nodePos(def.node);
  const sameScopeDef = enclosingFunction(def.node, parents) === awaitFn;
  const defAfter =
    !inLoop && sameScopeDef && defPos != null && awaitPos != null && defPos > awaitPos;
  const calls = [...unwrapPromiseInit(def.node.init, context)];
  if (priorWrites.length === 0 && !defAfter) {
    return calls.length ? { uncertain: false, calls } : null;
  }
  if (!def.node.init && !defAfter && !inLoop && priorWrites.length === 1) {
    const ref = priorWrites[0];
    const assign = parents?.get(ref.identifier) ?? ref.identifier?.parent;
    if (
      assign?.type === "AssignmentExpression" &&
      assign.operator === "=" &&
      assign.left === ref.identifier &&
      dominatesInBlock(assign, awaitNode, parents)
    ) {
      const assignedCalls = unwrapPromiseInit(assign.right, context);
      return assignedCalls.length ? { uncertain: false, calls: assignedCalls } : null;
    }
  }
  for (const ref of priorWrites) {
    const assign = ref.identifier?.parent;
    if (assign?.type === "AssignmentExpression" && assign.left === ref.identifier) {
      calls.push(...unwrapPromiseInit(assign.right, context));
    }
  }
  return calls.length ? { uncertain: true, calls } : null;
}

module.exports = {
  combinatorCall,
  combinatorCalls,
  isPromiseCombinatorCall,
  storedPromiseTargets,
};
