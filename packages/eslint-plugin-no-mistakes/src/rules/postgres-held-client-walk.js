"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { isNullishOptionalCall } = require("./postgres-held-client-checkout");
const { execClass } = require("./postgres-held-client-class");
const { dropReleased, execFunction } = require("./postgres-held-client-fn");
const {
  addHold,
  asFunction,
  bindClient,
  connectCallback,
  judge,
  normal,
  releaseKey,
  transactionCallback,
  without,
} = require("./postgres-held-client-holds");
const { NON_CLIENT, unionNormal, unionState } = require("./postgres-held-client-join");

function recordThrow(held, state) {
  const top = state.throwStacks?.at(-1);
  if (!top || !held?.map) return;
  const joined = unionState([top, held]);
  top.map = joined.map;
  top.bindings = joined.bindings;
}

function execCall(node, held, state, awaited = false) {
  const special =
    transactionCallback(node, state.context, state.env) ??
    connectCallback(node, state.context, state.env);
  const calleeNode = unwrapExpression(node.callee);
  const iifeFn = !special && isFunction(calleeNode) ? calleeNode : null;
  let current = iifeFn ? held : execExpression(node.callee, held, state);
  for (const arg of node.arguments ?? []) {
    if (!arg || current.mode !== "normal") continue;
    if (
      special &&
      (arg === special.argument || asFunction(arg, state.context, state.env) === special.fn)
    ) {
      continue;
    }
    current = execExpression(arg, current, state);
  }
  if (current.mode !== "normal") return current;
  const released = releaseKey(node, current, state.context);
  if (!released) recordThrow(current, state);
  if (!isNullishOptionalCall(node, current, state.context, state.env)) {
    judge(node, current, state);
  }
  if (released) current = without(current, released);
  if (iifeFn) {
    const exit = execFunction(iifeFn, current, state, node.arguments?.length, node.arguments);
    if ((!iifeFn.async || awaited) && exit?.mode === "normal") return exit;
    return current;
  }
  if (current.mode === "normal" && calleeNode?.type === "Identifier") {
    const fn = asFunction(calleeNode, state.context, state.env);
    if (fn) current = dropReleased(current, fn, state.context, awaited);
  }
  if (special) {
    execFunction(special.fn, addHold(current, special, state.context), state, special.arity);
  }
  return current;
}

function execExpression(node, held, state, awaited = false) {
  const current = unwrapExpression(node);
  if (!current || held.mode !== "normal") return held;
  if (isFunction(current)) {
    execFunction(current, normal(new Map()), state);
    return held;
  }
  switch (current.type) {
    case "CallExpression":
      return execCall(current, held, state, awaited);
    case "AssignmentExpression": {
      const left = unwrapExpression(current.left);
      let next = held;
      if (left?.type === "MemberExpression") {
        next = execExpression(left.object, held, state);
        if (left.computed && next.mode === "normal") {
          next = execExpression(left.property, next, state);
        }
      } else if (current.operator !== "=") {
        next = execExpression(current.left, held, state);
      }
      if (next.mode !== "normal") return next;
      const beforeRight = next;
      if (current.operator === "||=" || current.operator === "&&=" || current.operator === "??=") {
        let rightEntry = beforeRight;
        if (current.operator !== "&&=" && left?.type === "Identifier") {
          const lhsVar = resolveVariable(left, state.context);
          const lhsHold = lhsVar ? beforeRight.bindings?.get(lhsVar) : null;
          if (lhsHold && lhsHold !== NON_CLIENT && beforeRight.map?.has(lhsHold)) {
            rightEntry = without(beforeRight, lhsHold);
          }
        }
        const afterRight = execExpression(current.right, rightEntry, state);
        const assigned =
          afterRight.mode === "normal"
            ? bindClient(left, current.right, afterRight, state.context, state.env)
            : afterRight;
        return unionNormal([beforeRight, assigned], beforeRight);
      }
      next = execExpression(current.right, next, state);
      if (current.operator !== "=" || next.mode !== "normal") return next;
      return bindClient(left, current.right, next, state.context, state.env);
    }
    case "SequenceExpression":
      return (current.expressions ?? []).reduce(
        (flow, expression) => execExpression(expression, flow, state),
        held,
      );
    case "AwaitExpression":
      recordThrow(held, state);
      if (state.env.onAwait && held.map.size > 0) {
        const previousHeld = state.env.held;
        const previousBindings = state.env.heldBindings;
        state.env.held = held.map;
        state.env.heldBindings = held.bindings;
        try {
          state.env.onAwait(current, held.map);
        } finally {
          state.env.held = previousHeld;
          state.env.heldBindings = previousBindings;
        }
      }
      return execExpression(current.argument, held, state, true);
    case "YieldExpression":
    case "UnaryExpression":
    case "UpdateExpression":
      return execExpression(current.argument, held, state);
    case "BinaryExpression":
      return execExpression(current.right, execExpression(current.left, held, state), state);
    case "LogicalExpression": {
      const left = execExpression(current.left, held, state);
      if (left.mode !== "normal") return left;
      return unionNormal([left, execExpression(current.right, left, state)], held);
    }
    case "ConditionalExpression": {
      const tested = execExpression(current.test, held, state);
      if (tested.mode !== "normal") return tested;
      const consequent = execExpression(current.consequent, tested, state);
      const alternate = execExpression(current.alternate, tested, state);
      return unionNormal([consequent, alternate], tested);
    }
    case "ArrayExpression":
    case "TemplateLiteral":
      return (current.elements ?? current.expressions ?? []).reduce(
        (flow, item) => (item ? execExpression(item, flow, state) : flow),
        held,
      );
    case "ObjectExpression":
      return (current.properties ?? []).reduce((flow, property) => {
        if (!property || flow.mode !== "normal") return flow;
        if (property.type === "SpreadElement")
          return execExpression(property.argument, flow, state);
        const key = property.computed ? execExpression(property.key, flow, state) : flow;
        return property.value ? execExpression(property.value, key, state) : key;
      }, held);
    case "NewExpression":
      recordThrow(held, state);
      return walkNode(current, held, state, ["callee", "arguments"]);
    case "TaggedTemplateExpression":
      return walkNode(current, held, state, ["tag", "quasi"]);
    case "MemberExpression": {
      const object = execExpression(current.object, held, state);
      return current.computed ? execExpression(current.property, object, state) : object;
    }
    case "ClassExpression":
      return execClass(current, held, state);
    case "Identifier":
    case "Literal":
    case "ThisExpression":
    case "Super":
    case "MetaProperty":
      return held;
    default:
      return walkNode(current, held, state);
  }
}

function walkNode(node, held, state, onlyKeys) {
  let current = held;
  const keys = onlyKeys ?? state.context.sourceCode?.visitorKeys?.[node.type] ?? [];
  for (const key of keys) {
    const value = node[key];
    const children = Array.isArray(value) ? value : value ? [value] : [];
    for (const child of children) {
      if (!child?.type || current.mode !== "normal") continue;
      current = execExpression(child, current, state);
    }
  }
  return current;
}

module.exports = { execClass, execExpression, execFunction, recordThrow };
