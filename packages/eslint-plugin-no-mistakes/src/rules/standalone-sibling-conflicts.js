"use strict";

const { unwrapExpression } = require("./async-ast");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { resolveStaticLiteral, staticKey } = require("./sibling-option-properties");

// Keep a bounded set of possible executions. Dropping paths can only lose
// evidence, never combine keys from two incompatible executions.
const MAX_PATHS = 64;

function branch(states, test, truthy, sourceCode) {
  const guard = unwrapExpression(test);
  if (guard.type === "UnaryExpression" && guard.operator === "!") {
    return branch(states, guard.argument, !truthy, sourceCode);
  }
  const literal = resolveStaticLiteral(guard, sourceCode);
  if (literal.known) return Boolean(literal.value) === truthy ? states : [];
  if (guard.type !== "Identifier") return states;
  return states.flatMap((state) => {
    const previous = state.guards.get(guard.name);
    if (previous !== undefined) return previous === truthy ? [state] : [];
    return [{ ...state, guards: new Map(state.guards).set(guard.name, truthy) }];
  });
}

function alternatives(expression, states, sourceCode, visit) {
  const node = unwrapExpression(expression);
  if (node.type !== "ConditionalExpression") return visit(node, states);
  const arm = (value, truthy) =>
    alternatives(value, branch(states, node.test, truthy, sourceCode), sourceCode, visit);
  return [...arm(node.consequent, true), ...arm(node.alternate, false)].slice(0, MAX_PATHS);
}

function hasStandaloneConflict(object, entry, sourceCode) {
  function spread(node, states) {
    if (node.type === "LogicalExpression" && node.operator === "&&") {
      const skipped = branch(states, node.left, false, sourceCode);
      const included = branch(states, node.left, true, sourceCode);
      return [...skipped, ...alternatives(node.right, included, sourceCode, spread)].slice(
        0,
        MAX_PATHS,
      );
    }
    if (node.type !== "ObjectExpression") return states.map(({ guards }) => ({ guards }));
    for (const property of node.properties) {
      if (property.type === "SpreadElement") {
        states = alternatives(property.argument, states, sourceCode, spread);
        continue;
      }
      const key = staticKey(property);
      if (key == null) states = states.map(({ guards }) => ({ guards }));
      else if (key === entry.whenProperty || key === entry.forbidProperty) {
        states = alternatives(property.value, states, sourceCode, (value, paths) => {
          if (key === entry.forbidProperty) {
            const present =
              property.kind !== "init" || !isDefinitelyUndefinedValue(value, sourceCode);
            return paths.map((path) => ({ ...path, present }));
          }
          const literal = resolveStaticLiteral(value, sourceCode);
          const matches =
            property.kind === "init" && literal.known && literal.value === entry.whenValue;
          return paths.map((path) => ({ ...path, matches }));
        });
      }
    }
    return states;
  }
  return spread(object, [{ guards: new Map() }]).some((path) => path.matches && path.present);
}

module.exports = { hasStandaloneConflict };
