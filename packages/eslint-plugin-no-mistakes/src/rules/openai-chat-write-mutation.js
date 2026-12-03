"use strict";

const { unwrapTransparentParent } = require("./async-ast");
const { ARRAY_METHODS } = require("./no-object-mutation-ast");
const { arrayIndex } = require("./openai-chat-array");

const ANY_ARRAY_INDEX = Symbol("array index");

function indexWrites(writes) {
  const byFirst = new Map();
  for (const write of writes) {
    const key = write.path[0] ?? null;
    const bucket = byFirst.get(key);
    if (bucket) bucket.push(write);
    else byFirst.set(key, [write]);
  }
  return { all: writes, byFirst };
}

function writesMatchingPrefix({ all, byFirst }, path, minIndex) {
  const first = path[0];
  if (minIndex != null || first == null || first === ANY_ARRAY_INDEX) return all;
  const exact = byFirst.get(first);
  const shared = byFirst.get(null);
  return exact && shared ? shared.concat(exact) : (exact ?? shared ?? []);
}

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (path[index] === ANY_ARRAY_INDEX) {
      if (write[index] != null && !arrayIndex(write[index])) return false;
    } else if (path[index] != null && write[index] != null && write[index] !== path[index]) {
      return false;
    }
  }
  return true;
}

function isNestedRowPath(path, base) {
  return path.slice(base.length).every((key) => key === null || arrayIndex(key));
}

function mutationFact({ node, names, member }) {
  if (
    member &&
    node.parent?.type === "CallExpression" &&
    node.parent.callee === unwrapTransparentParent(member)
  ) {
    const method = names.at(-1);
    if (method === null || ARRAY_METHODS.has(method)) {
      const args = node.parent.arguments;
      const removalOnly =
        method === "pop" ||
        method === "shift" ||
        (method === "splice" &&
          args.length <= 2 &&
          args.every((arg) => arg.type !== "SpreadElement"));
      return { receiver: names.slice(0, -1), method, removalOnly };
    }
  }
  return null;
}

function mutationMatches(
  { receiver, method, removalOnly },
  base,
  includeNestedRows,
  skipReorderOnly,
) {
  if (skipReorderOnly && (method === "reverse" || method === "sort" || removalOnly)) return false;
  return (
    blocksProperty(receiver, base) &&
    (receiver.length === base.length ||
      (includeNestedRows && receiver.length > base.length && isNestedRowPath(receiver, base)))
  );
}

function hasMovingMutation(variable, base, factsOf, seen = new Set(), budget = { remaining: 64 }) {
  if (!variable || seen.has(variable) || budget.remaining === 0) return false;
  budget.remaining -= 1;
  const next = new Set(seen).add(variable);
  const { mutations, aliases, holders } = factsOf(variable);
  return (
    mutations.some(
      ({ receiver, method, removalOnly }) =>
        receiver.length === base.length &&
        blocksProperty(receiver, base) &&
        (method === "reverse" ||
          method === "sort" ||
          method === "shift" ||
          (method === "splice" && removalOnly)),
    ) ||
    aliases.some(
      ({ variable: alias, prefix, complete }) =>
        complete &&
        prefix.length <= base.length &&
        blocksProperty(prefix, base) &&
        hasMovingMutation(alias, base.slice(prefix.length), factsOf, next, budget),
    ) ||
    holders.some(({ variable: holder, key }) =>
      hasMovingMutation(holder, [key, ...base], factsOf, next, budget),
    )
  );
}

function pathAfterArrayMove(path, firstIndex, lastIndex, variable, factsOf) {
  let moved = path;
  for (let index = firstIndex; index <= lastIndex; index += 1) {
    if (!arrayIndex(path[index]) || !hasMovingMutation(variable, moved.slice(0, index), factsOf))
      continue;
    if (moved === path) moved = path.slice();
    moved[index] = ANY_ARRAY_INDEX;
  }
  return moved;
}

module.exports = {
  blocksProperty,
  indexWrites,
  isNestedRowPath,
  mutationFact,
  mutationMatches,
  pathAfterArrayMove,
  writesMatchingPrefix,
};
