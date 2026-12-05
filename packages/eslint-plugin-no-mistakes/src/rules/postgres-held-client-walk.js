"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { execClass } = require("./postgres-held-client-class");
const {
  addHold,
  asFunction,
  bindClient,
  connectCallback,
  judge,
  normal,
  releaseKey,
  unionMaps,
  unionNormal,
  transactionCallback,
  without,
} = require("./postgres-held-client-holds");

function parameterDefault(param) {
  return param?.type === "AssignmentPattern" ? param.right : null;
}

function withDefaults(fn, held, state, arity) {
  if (typeof arity !== "number" || held.mode !== "normal") return held;
  let current = held;
  for (
    let index = arity;
    index < (fn.params?.length ?? 0) && current.mode === "normal";
    index += 1
  ) {
    const value = parameterDefault(fn.params[index]);
    if (value) current = execExpression(value, current, state);
  }
  if (current === held || current.mode !== "normal") return held;
  return normal(unionMaps([held, current]));
}

function execFunction(fn, held, state, arity) {
  const { execList } = require("./postgres-held-client-statements");
  if (!isFunction(fn) || state.stack.has(fn)) return;
  if (held.map.size === 0 && state.seen.has(fn)) return;
  if (held.map.size === 0) state.seen.add(fn);
  state.stack.add(fn);
  const entry = withDefaults(fn, held, state, arity);
  try {
    if (fn.body?.type === "BlockStatement") execList(fn.body.body, entry, state);
    else if (fn.body) execExpression(fn.body, entry, state);
  } finally {
    state.stack.delete(fn);
  }
}

function execCall(node, held, state) {
  const special =
    transactionCallback(node, state.context, state.env) ??
    connectCallback(node, state.context, state.env);
  let current = execExpression(node.callee, held, state);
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
  judge(node, current, state);
  const released = releaseKey(node, current, state.context);
  if (released) current = without(current, released);
  const helper = unwrapExpression(node.callee);
  if (current.mode === "normal" && helper?.type === "Identifier") {
    const fn = asFunction(helper, state.context, state.env);
    if (fn) current = dropReleased(current, fn, state.context);
  }
  if (special) {
    execFunction(special.fn, addHold(current, special, state.context), state, special.arity);
  }
  return current;
}

function dropReleased(held, fn, context) {
  const statements =
    fn.body?.type === "BlockStatement" ? (fn.body.body ?? []) : fn.body ? [fn.body] : [];
  let current = held;
  for (const statement of statements) {
    const expression =
      statement?.type === "ExpressionStatement"
        ? unwrapExpression(statement.expression)
        : statement?.type === "CallExpression"
          ? statement
          : null;
    if (expression?.type !== "CallExpression") return current;
    const key = releaseKey(expression, current, context);
    if (!key) return current;
    current = without(current, key);
  }
  return current;
}

function execExpression(node, held, state) {
  const current = unwrapExpression(node);
  if (!current || held.mode !== "normal") return held;
  if (isFunction(current)) {
    execFunction(current, normal(new Map()), state);
    return held;
  }
  switch (current.type) {
    case "CallExpression":
      return execCall(current, held, state);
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
      return (current.elements ?? []).reduce(
        (flow, element) => (element ? execExpression(element, flow, state) : flow),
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
    case "TaggedTemplateExpression":
      return walkNode(
        current,
        held,
        state,
        current.type === "NewExpression" ? ["callee", "arguments"] : ["tag", "quasi"],
      );
    case "TemplateLiteral":
      return (current.expressions ?? []).reduce(
        (flow, expression) => execExpression(expression, flow, state),
        held,
      );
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

module.exports = { execClass, execExpression, execFunction };
