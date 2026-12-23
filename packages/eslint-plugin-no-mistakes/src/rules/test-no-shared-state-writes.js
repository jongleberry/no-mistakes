"use strict";

const { isTransparentExpression } = require("./async-ast");
const { mutationSegments } = require("./test-no-shared-state-helpers");
const { COPIES, LOOKUPS, freshArguments, functionValue } = require("./test-no-shared-state-calls");
const {
  ANYWHERE,
  below,
  contains,
  enterFunction,
  overlaps,
} = require("./test-no-shared-state-paths");

const PATTERN_PARTS = new Set(["ArrayPattern", "ObjectPattern", "Property", "RestElement"]);
const READS = new Set([...COPIES, ...LOOKUPS, "has", "includes", "indexOf", "join"]);

// The arguments that a list method puts into the list.
function addedElements(method, args) {
  if (method === "push" || method === "unshift") return args;
  if (method === "splice") return args.slice(2);
  return method === "fill" ? args.slice(0, 1) : null;
}

// Another name for the object at `at`: `const list = users`, `const { items } = state`, a loop
// variable or a parameter. What the file puts there also lands in the variable.
function freshAliases(binding, owner, at, path, state) {
  const target = binding.type === "AssignmentPattern" ? binding.left : binding;
  const from = target.type === "Identifier" ? at : [...at, null];
  if (!overlaps(from, path)) return true;
  return state.context.sourceCode
    .getDeclaredVariables(owner)
    .filter((variable) => contains(target, variable.defs[0].name))
    .every((variable) => freshWrites(variable, below(path, from.length), state));
}

function freshMethodCall(call, keys, path, state) {
  const at = keys.slice(0, -1);
  if (!overlaps([...at, null], path)) return true;
  const method = keys.at(-1);
  const added = addedElements(method, call.arguments);
  if (added)
    return added.every((argument) =>
      state.isFresh(
        argument,
        below(path, argument.type === "SpreadElement" ? at.length : at.length + 1),
        state,
      ),
    );
  return call.arguments.every((argument) => {
    const fn = functionValue(argument, state.context);
    if (!fn) return READS.has(method) || freshArguments([argument], state);
    const inside = enterFunction(fn, () => false, state);
    return !fn.params[0] || freshAliases(fn.params[0], fn, [...at, null], path, inside);
  });
}

// `Object.assign(state, defaults)` and `seed(users, admin)` fill the object they are given.
function freshFill(call, target, at, path, state) {
  if (!overlaps([...at, null], path)) return true;
  const others = call.arguments.filter((argument) => argument !== target);
  const index = call.arguments.indexOf(target);
  const fn = functionValue(call.callee, state.context);
  if (!fn) return index > 0 || freshArguments(others, state);
  const param = fn.params[index];
  const inside = enterFunction(fn, () => freshArguments(others, state), state);
  return !param || freshAliases(param, fn, at, path, inside);
}

// What a destructuring assignment reads, when `node` is one of its targets.
function patternSource(node) {
  let pattern = node;
  while (PATTERN_PARTS.has(pattern.parent.type)) pattern = pattern.parent;
  const { left, right } = pattern.parent;
  return left === pattern && pattern !== node ? right : null;
}

// Is what this use of a variable puts at `path` a new object?
function freshUse(identifier, path, state) {
  let target = identifier;
  while (target.parent.object === target || isTransparentExpression(target.parent))
    target = target.parent;
  const use = target.parent;
  const at = mutationSegments(target);
  switch (use.type) {
    case "AssignmentExpression":
      return (
        use.left !== target ||
        at.length === 0 ||
        !overlaps(at, path) ||
        state.isFresh(use.right, below(path, at.length), state)
      );
    case "CallExpression":
      if (use.callee !== target) return freshFill(use, target, at, path, state);
      return at.length === 0 || freshMethodCall(use, at, path, state);
    case "VariableDeclarator":
      return freshAliases(use.id, use, at, path, state);
    case "ForOfStatement":
      return (
        use.right !== target ||
        use.left.type !== "VariableDeclaration" ||
        freshAliases(use.left.declarations[0].id, use.left, [...at, null], path, state)
      );
    default: {
      // `[state.owner] = users`
      const source = patternSource(target);
      return !source || !overlaps(at, path) || state.isFresh(source, [ANYWHERE], state);
    }
  }
}

function freshWrites(variable, path, state) {
  const { references } = variable;
  if (state.seen.has(references)) return true;
  const inside = { ...state, seen: new Set(state.seen).add(references) };
  return references.every(({ identifier }) => freshUse(identifier, path, inside));
}

module.exports = { freshUse, freshWrites };
