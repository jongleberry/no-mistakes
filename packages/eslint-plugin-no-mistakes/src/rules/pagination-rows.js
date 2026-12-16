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
  if (direct) return { call: direct, trimmed: false, size: null };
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
  if (writes.length === 0) return { call, trimmed: false, size: null };
  // Only a plain reassignment to a slice of the same row property is understood; any other
  // write, including a slice of some other list, is not judged.
  const sliced = writes.every(({ target: written, assignment }) => {
    const value = unwrapExpression(assignment?.right);
    const callee = value?.type === "CallExpression" ? unwrapExpression(value.callee) : null;
    return (
      staticPath(written) === path &&
      assignment?.operator === "=" &&
      callee !== null &&
      memberPropertyName(callee) === "slice" &&
      staticPath(unwrapExpression(callee.object)) === path &&
      sliceTrim(value) !== undefined
    );
  });
  if (!sliced) return null;
  // `slice(0)` copies the list, so it leaves the fetch untrimmed.
  const trims = writes.map(({ assignment }) => sliceTrim(unwrapExpression(assignment.right)));
  const last = trims.filter(Boolean).at(-1);
  // A later slice cannot restore rows an earlier one removed, so the page is at most the
  // tightest cap among the slices that always run before the comparison.
  const caps = writes
    .map(({ assignment }, index) => (always(assignment, target) ? trims[index]?.size : null))
    .filter((size) => typeof size === "number");
  return {
    call,
    trimmed: Boolean(last),
    size: caps.length > 0 ? Math.min(...caps) : null,
  };
}

// True when the assignment is a statement of a block that also holds `later`, so it runs
// whenever `later` does. A write inside an `if`, loop or other nested block may not, and
// neither does one before a nested function that may be called before the write.
function always(assignment, later) {
  const statement = assignment.parent;
  const block = statement?.parent;
  if (
    statement?.type !== "ExpressionStatement" ||
    (block?.type !== "BlockStatement" && block?.type !== "Program") ||
    block.range[0] > later.range[0] ||
    later.range[1] > block.range[1]
  ) {
    return false;
  }
  for (let node = later.parent; node && node !== block; node = node.parent) {
    if (/Function/.test(node.type)) return false;
  }
  return true;
}

function numberValue(node) {
  if (node?.type === "Literal" && typeof node.value === "number") return node.value;
  if (node?.type === "UnaryExpression" && node.operator === "-") {
    const inner = numberValue(unwrapExpression(node.argument));
    return inner === null ? null : -inner;
  }
  return null;
}

// `slice(0, n)` and `slice(-n)` cut a page down to its size (`size` is the literal n, or null),
// and `slice(0)` is a copy (`false`). `slice(1)` drops a cursor row and `slice(0, -1)` drops
// the extra row, so neither is understood (`undefined`).
function sliceTrim(call) {
  const [start, end] = call.arguments.map((argument) => unwrapExpression(argument));
  const from = numberValue(start);
  if (call.arguments.length === 1) {
    if (from === 0) return false;
    return from !== null && from < 0 ? { size: -from } : undefined;
  }
  if (call.arguments.length !== 2 || from !== 0) return undefined;
  const to = numberValue(end);
  if (to !== null && to < 0) return undefined;
  return { size: to };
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
