"use strict";

const { unwrapExpression } = require("./async-ast");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const {
  guardTruth,
  hasStableReads,
  resolveStaticLiteral,
  staticKey,
} = require("./sibling-option-properties");

const MATCHES = 1;
const PRESENT = 2;
// The current spread source has not defined the forbidden key yet.
const UNTOUCHED = 4;
const MAX_GUARDS = 32;

// Never assume that an arbitrary expression can take either branch. For
// example, two comparisons in a conjunction may exclude one another.
function guardOf(test, sourceCode) {
  const node = unwrapExpression(test);
  if (node.type === "UnaryExpression" && node.operator === "!") {
    const guard = guardOf(node.argument, sourceCode);
    return { ...guard, positive: !guard.positive };
  }
  const truth = guardTruth(node, sourceCode);
  if (truth !== null) return { positive: truth };
  if (node.type === "Identifier" && hasStableReads(node, sourceCode)) {
    return { key: node.name, positive: true };
  }
  if (node.type === "BinaryExpression" && ["===", "!=="].includes(node.operator)) {
    const left = unwrapExpression(node.left);
    const right = unwrapExpression(node.right);
    const [name, value] = left.type === "Identifier" ? [left, right] : [right, left];
    if (
      name.type === "Identifier" &&
      value.type === "Literal" &&
      !value.regex &&
      typeof value.value !== "bigint" &&
      hasStableReads(name, sourceCode)
    ) {
      return { key: JSON.stringify([name.name, value.value]), positive: node.operator === "===" };
    }
  }
  return { key: null };
}

// Copying a getter can change later properties, even if its own key is
// unrelated. Only a single literal return is safe to read as data here.
function hasUnknownGetter(property) {
  if (property.kind !== "get") return false;
  const statements = property.value.body.body;
  return (
    statements.length !== 1 ||
    statements[0].type !== "ReturnStatement" ||
    unwrapExpression(statements[0].argument)?.type !== "Literal"
  );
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
    if (key === null) return yes() & no();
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
    if (node.type !== "ObjectExpression") {
      // Falsy primitives contribute no enumerable properties.
      return guardTruth(node, sourceCode) === false ? facts : 0;
    }
    if (node !== object && node.properties.some(hasUnknownGetter)) return 0;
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
