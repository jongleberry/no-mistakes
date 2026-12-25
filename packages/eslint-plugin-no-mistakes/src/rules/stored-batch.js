"use strict";

const { findContainingFunction, unwrapTransparentParent } = require("./async-ast");
const { ARRAY_METHODS, methodName } = require("./no-object-mutation-ast");

// The references to `tasks` in `const tasks = items.map(run)`. `batch` is the outermost
// expression of the `map` call. A `let` can hold another value at the wait, so it has none.
function storedReferences(context, batch) {
  const { parent } = batch;
  if (
    parent.type !== "VariableDeclarator" ||
    parent.id.type !== "Identifier" ||
    parent.parent.kind !== "const"
  )
    return [];
  return context.sourceCode.getDeclaredVariables(parent)[0].references;
}

// Where the function that stores the batch reads it whole: each `tasks`, or the array
// around `...tasks`.
function storedBatchLists(context, batch) {
  return storedReferences(context, batch)
    .filter(
      ({ identifier }) => findContainingFunction(identifier) === findContainingFunction(batch),
    )
    .map(({ identifier }) => {
      const value = unwrapTransparentParent(identifier);
      const spread = value.parent.type === "SpreadElement" ? value.parent.parent : null;
      return spread?.type === "ArrayExpression" ? unwrapTransparentParent(spread) : value;
    });
}

function changesArray(identifier) {
  const value = unwrapTransparentParent(identifier);
  const member = value.parent;
  if (member.type !== "MemberExpression" || member.object !== value) return false;
  const target = unwrapTransparentParent(member);
  const { parent } = target;
  if (parent.type === "CallExpression")
    return parent.callee === target && ARRAY_METHODS.has(methodName(member));
  return (
    (parent.type === "AssignmentExpression" && parent.left === target) ||
    parent.type === "UpdateExpression" ||
    (parent.type === "UnaryExpression" && parent.operator === "delete")
  );
}

// `tasks.push(other)`, `tasks.length = 5` or `delete tasks[0]` above the wait.
function changedBefore(context, batch, wait) {
  return storedReferences(context, batch).some(
    ({ identifier }) => identifier.range[0] < wait.range[0] && changesArray(identifier),
  );
}

module.exports = { changedBefore, storedBatchLists };
