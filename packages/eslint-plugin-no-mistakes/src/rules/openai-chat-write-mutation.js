"use strict";

const { unwrapTransparentParent } = require("./async-ast");
const { ARRAY_METHODS } = require("./no-object-mutation-ast");
const { arrayIndex } = require("./openai-chat-array");

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (path[index] != null && write[index] != null && write[index] !== path[index]) return false;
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
  skipRootReorder,
) {
  if (
    skipRootReorder &&
    receiver.length === base.length &&
    (method === "reverse" || method === "sort" || removalOnly)
  )
    return false;
  return (
    blocksProperty(receiver, base) &&
    (receiver.length === base.length ||
      (includeNestedRows && receiver.length > base.length && isNestedRowPath(receiver, base)))
  );
}

module.exports = { blocksProperty, isNestedRowPath, mutationFact, mutationMatches };
