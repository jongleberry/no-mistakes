"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { coversPath, memberWrites, rootIdentifier, staticPath } = require("./pagination-bounds");
const { growthBetween, rowGrowthCalls } = require("./pagination-row-growth");
const { always } = require("./pagination-statement-lists");

// Returns the fetch call behind `rows`. `trimmed` is set when a row property was reassigned
// to a sliced list after the fetch, so the comparison reads the trimmed list, not the fetch.
// `destructured` is set for `const { rows } = await fetch()`.
function fetchedListCall(rows, context, bounds) {
  const direct = directListCall(rows, context);
  if (direct) return { call: direct, trimmed: false, size: null };
  const target = unwrapExpression(rows);
  const destructured = destructuredListCall(target, context, bounds);
  if (destructured) return { call: destructured, trimmed: false, size: null, destructured: true };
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
  const variable = root ? resolveVariable(root, context) : null;
  const writes = memberWrites(variable).filter(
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
  const growthCalls = rowGrowthCalls(variable, path);
  // A later slice cannot restore rows an earlier one removed, so the page is at most the
  // tightest cap among the slices that always run before the comparison. Known inserts raise
  // that cap; unknown growth drops it.
  const caps = writes
    .map(({ assignment }, index) => {
      const size = trims[index]?.size;
      if (!always(assignment, target) || typeof size !== "number") return null;
      const growth = growthBetween(growthCalls, assignment, target, context);
      return growth === null ? null : size + growth;
    })
    .filter((size) => typeof size === "number");
  return {
    call,
    trimmed: Boolean(last),
    size: caps.length > 0 ? Math.min(...caps) : null,
  };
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

// `const { rows } = await fetch()` reads the same row property as `result.rows`.
function destructuredListCall(rows, context, bounds) {
  const variable = rows?.type === "Identifier" ? resolveVariable(rows, context) : null;
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (def?.parent?.kind !== "const" || def.node.id.type !== "ObjectPattern") return null;
  const property = def.node.id.properties.find((item) => item.value === def.name);
  if (!property || property.computed || !bounds.rows.has(property.key.name)) return null;
  // A `for...of` variable has no initializer, and `listCall` finds no fetch for it.
  const source = unwrapExpression(def.node.init);
  if (source?.type !== "Identifier") return listCall(source);
  // `result.rows = cached` before this line replaces the fetched rows.
  const path = `${source.name}.${property.key.name}`;
  const replaced = memberWrites(resolveVariable(source, context)).some(
    ({ target }) => coversPath(staticPath(target), path) && target.range[0] < source.range[0],
  );
  return replaced ? null : directListCall(source, context);
}

function directListCall(rows, context) {
  return listCall(stableConstInitializer(unwrapExpression(rows), context, new Set()));
}

function listCall(node) {
  const init = unwrapExpression(node);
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
