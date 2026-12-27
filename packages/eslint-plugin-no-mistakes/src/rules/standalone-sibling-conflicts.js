"use strict";

const { unwrapExpression } = require("./async-ast");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { hasStableReads, resolveStaticLiteral, staticKey } = require("./sibling-option-properties");

const MATCHES = 1;
const PRESENT = 2;
// The current spread source has not defined the forbidden key yet.
const UNTOUCHED = 4;
const MAX_GUARDS = 32;

// Only share tests that avoid calls, getters and implicit coercion. A member
// expression can return a different getter result on each evaluation.
function canShareGuard(expression, sourceCode) {
  const node = unwrapExpression(expression);
  switch (node.type) {
    case "Identifier":
      return hasStableReads(node, sourceCode);
    case "ThisExpression":
    case "Literal":
      return true;
    case "LogicalExpression":
    case "BinaryExpression":
      return (
        ["&&", "||", "??", "===", "!=="].includes(node.operator) &&
        canShareGuard(node.left, sourceCode) &&
        canShareGuard(node.right, sourceCode)
      );
    case "UnaryExpression":
      return node.operator === "!" && canShareGuard(node.argument, sourceCode);
    default:
      return false;
  }
}

function guardOf(test, sourceCode) {
  const node = unwrapExpression(test);
  if (node.type === "UnaryExpression" && node.operator === "!") {
    const guard = guardOf(node.argument, sourceCode);
    return { ...guard, positive: !guard.positive };
  }
  const literal = resolveStaticLiteral(node, sourceCode);
  if (literal.known) return { positive: Boolean(literal.value) };
  if (!canShareGuard(node, sourceCode)) return { key: node, positive: true };
  if (node.type === "BinaryExpression" && ["===", "!=="].includes(node.operator)) {
    const operands = [node.left, node.right].map((operand) =>
      sourceCode.getText(unwrapExpression(operand)),
    );
    return { key: JSON.stringify(operands), positive: node.operator === "===" };
  }
  return { key: "test:" + sourceCode.getText(node), positive: true };
}

// Evaluate once without assumptions, then with each guard true and false.
// Keep only facts shared by both arms of an unrelated guard. This proves
// co-occurrence without enumerating combinations of independent conditions.
function hasStandaloneConflict(object, entry, sourceCode) {
  const guards = new Map();
  const keys = new Set();

  function choose(test, assumed, yes, no) {
    if (!guards.has(test)) guards.set(test, guardOf(test, sourceCode));
    const { key, positive } = guards.get(test);
    if (key === undefined) return positive ? yes() : no();
    if (keys.size < MAX_GUARDS) keys.add(key);
    if (assumed?.key === key) return assumed.value === positive ? yes() : no();
    return yes() & no();
  }

  function evaluate(expression, assumed, visit) {
    const node = unwrapExpression(expression);
    if (node.type !== "ConditionalExpression") return visit(node);
    return choose(
      node.test,
      assumed,
      () => evaluate(node.consequent, assumed, visit),
      () => evaluate(node.alternate, assumed, visit),
    );
  }

  function propertyFact(property, key, value) {
    if (key === entry.forbidProperty) {
      return property.kind !== "init" || !isDefinitelyUndefinedValue(value, sourceCode)
        ? PRESENT
        : 0;
    }
    const literal = resolveStaticLiteral(value, sourceCode);
    return property.kind === "init" && literal.known && literal.value === entry.whenValue
      ? MATCHES
      : 0;
  }

  function spread(node, facts, assumed) {
    let getter = false;
    const include = (value) => spread(value, facts, assumed);
    if (node.type === "LogicalExpression" && node.operator === "&&") {
      return choose(
        node.left,
        assumed,
        () => evaluate(node.right, assumed, include),
        () => facts,
      );
    }
    if (node.type !== "ObjectExpression") return 0;
    for (const property of node.properties) {
      if (property.type === "SpreadElement") {
        // Spreading copies values, never the source's accessor descriptor.
        const result = evaluate(property.argument, assumed, (value) =>
          spread(value, facts | UNTOUCHED, assumed),
        );
        if (!(result & UNTOUCHED)) getter = false;
        facts = result & (facts | MATCHES | PRESENT);
        continue;
      }
      const key = staticKey(property);
      if (key == null) {
        facts = 0;
        getter = false;
      } else if (key === entry.whenProperty || key === entry.forbidProperty) {
        if (key === entry.forbidProperty) {
          // Reading a setter-only descriptor returns undefined. A setter
          // preserves a preceding getter on the same object.
          if (property.kind === "set" && node !== object) {
            facts = (facts & MATCHES) | (getter ? PRESENT : 0);
            continue;
          }
          getter = property.kind === "get";
        }
        const keep = key === entry.whenProperty ? PRESENT | UNTOUCHED : MATCHES;
        facts =
          (facts & keep) |
          evaluate(property.value, assumed, (value) => propertyFact(property, key, value));
      }
    }
    return facts;
  }

  const conflict = (assumed) => spread(object, 0, assumed) === (MATCHES | PRESENT);
  if (conflict()) return true;
  for (const key of keys) {
    if (conflict({ key, value: true }) || conflict({ key, value: false })) return true;
  }
  return false;
}

module.exports = { hasStandaloneConflict };
