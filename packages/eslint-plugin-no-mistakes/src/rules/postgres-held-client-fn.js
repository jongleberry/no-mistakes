"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { paramId, releaseKey, without } = require("./postgres-held-client-holds");
const { normal, unionState } = require("./postgres-held-client-join");

function withDefaults(fn, held, state, arity, execExpression) {
  if (typeof arity !== "number" || held.mode !== "normal") return held;
  let current = held;
  for (
    let index = arity;
    index < (fn.params?.length ?? 0) && current.mode === "normal";
    index += 1
  ) {
    const param = fn.params[index];
    const value = param?.type === "AssignmentPattern" ? param.right : null;
    if (value) current = execExpression(value, current, state);
  }
  if (current === held || current.mode !== "normal") return held;
  const joined = unionState([held, current]);
  return normal(joined.map, joined.bindings);
}

function execFunction(fn, held, state, arity, iifeArgs) {
  const { execList } = require("./postgres-held-client-statements");
  const { execExpression } = require("./postgres-held-client-walk");
  if (!isFunction(fn) || state.stack.has(fn)) return null;
  if (held.map.size === 0 && state.seen.has(fn) && !iifeArgs) return null;
  if (held.map.size === 0 && !iifeArgs) state.seen.add(fn);
  state.stack.add(fn);
  const prevParams = state.env.paramExprs;
  if (iifeArgs && fn.params?.length) {
    const bound = new Map(prevParams ?? []);
    let sawSpread = false;
    for (let i = 0; i < fn.params.length; i += 1) {
      if (iifeArgs[i]?.type === "SpreadElement") sawSpread = true;
      if (sawSpread || !iifeArgs[i]) continue;
      const id = paramId(fn.params[i]);
      const variable = id ? resolveVariable(id, state.context) : null;
      if (variable) bound.set(variable, iifeArgs[i]);
    }
    state.env.paramExprs = bound;
  }
  const entry = withDefaults(fn, held, state, arity, execExpression);
  try {
    if (fn.body?.type === "BlockStatement") return execList(fn.body.body, entry, state);
    return execExpression(fn.body, entry, state);
  } finally {
    state.env.paramExprs = prevParams;
    state.stack.delete(fn);
  }
}

function containsAwait(node, context) {
  if (!node || typeof node !== "object") return false;
  if (node.type === "AwaitExpression") return true;
  if (isFunction(node)) return false;
  const keys = context.sourceCode?.visitorKeys?.[node.type] ?? [];
  for (const key of keys) {
    const value = node[key];
    if (
      Array.isArray(value)
        ? value.some((item) => containsAwait(item, context))
        : containsAwait(value, context)
    ) {
      return true;
    }
  }
  return false;
}

function dropReleased(held, fn, context, awaited = false) {
  if (fn?.generator) return held;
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
    if (fn.async && !awaited && containsAwait(expression, context)) return current;
    const key = releaseKey(expression, current, context);
    if (!key) return current;
    current = without(current, key);
  }
  return current;
}

module.exports = { dropReleased, execFunction };
