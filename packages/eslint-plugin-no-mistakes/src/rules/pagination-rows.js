"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { coversPath, memberWrites, rootIdentifier, staticPath } = require("./pagination-bounds");

// Returns the fetch call behind `rows`. `trimmed` is set when a row property was reassigned
// to a sliced list after the fetch, so the comparison reads the trimmed list, not the fetch.
function fetchedListCall(rows, context, bounds) {
  const direct = directListCall(rows, context);
  if (direct) return { call: direct, trimmed: false };
  const target = unwrapExpression(rows);
  if (
    bounds.rows.size === 0 ||
    target?.type !== "MemberExpression" ||
    !bounds.rows.has(memberPropertyName(target))
  ) {
    return null;
  }
  const call = directListCall(target.object, context);
  if (!call) return null;
  const root = rootIdentifier(target);
  const path = staticPath(target);
  if (path === null) return null;
  const writes = memberWrites(root ? resolveVariable(root, context) : null).filter(
    (write) =>
      coversPath(staticPath(write.target), path) && write.target.range[0] < target.range[0],
  );
  if (writes.length === 0) return { call, trimmed: false };
  // Only a plain reassignment to a slice is understood; any other write is not judged.
  const sliced = writes.every(({ target: written, assignment }) => {
    const value = unwrapExpression(assignment?.right);
    return (
      staticPath(written) === path &&
      assignment?.operator === "=" &&
      value?.type === "CallExpression" &&
      memberPropertyName(unwrapExpression(value.callee)) === "slice" &&
      startsAtZero(value)
    );
  });
  return sliced ? { call, trimmed: true } : null;
}

// Only `slice(0, n)` cuts a page down to its size; `slice(1)` drops a cursor row instead.
function startsAtZero(call) {
  const [start, end] = call.arguments.map((argument) => unwrapExpression(argument));
  return start?.type === "Literal" && start.value === 0 && end !== undefined;
}

function directListCall(rows, context) {
  const init = unwrapExpression(stableConstInitializer(unwrapExpression(rows), context, new Set()));
  const call = init?.type === "AwaitExpression" ? unwrapExpression(init.argument) : init;
  if (
    call?.type !== "CallExpression" ||
    memberPropertyName(unwrapExpression(call.callee)) === "slice"
  ) {
    return null;
  }
  return call;
}

module.exports = { fetchedListCall };
