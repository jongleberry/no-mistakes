"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { coversPath, memberWrites, rootIdentifier, staticPath } = require("./pagination-bounds");

const ARRAY_GROWTH_METHODS = new Set(["push", "splice", "unshift"]);

// Direct method calls on a static member path, through every reference to its root binding.
function memberMethodCalls(variable, path) {
  const calls = [];
  for (const { identifier } of variable?.references ?? []) {
    let object = identifier;
    while (object.parent?.type === "MemberExpression" && object.parent.object === object) {
      const member = object.parent;
      const call = member.parent;
      if (
        staticPath(object) === path &&
        call?.type === "CallExpression" &&
        call.callee === member
      ) {
        calls.push({ call, method: memberPropertyName(member) });
      }
      object = member;
    }
  }
  return calls;
}

// True when a direct push, unshift or inserting splice on the same rows list sits between
// the cap and the comparison. Such a call can restore rows the slice removed, so the cap is
// not an upper bound at the comparison.
function growthCallBetween(calls, start, end) {
  return calls.some(
    ({ call, method }) =>
      call.range[0] > start.range[1] &&
      call.range[0] < end.range[0] &&
      (method === "splice" ? call.arguments.length > 2 : call.arguments.length > 0),
  );
}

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
  const growthCalls = memberMethodCalls(variable, path).filter(({ method }) =>
    ARRAY_GROWTH_METHODS.has(method),
  );
  // A later slice cannot restore rows an earlier one removed, so the page is at most the
  // tightest cap among the slices that always run before the comparison.
  const caps = writes
    .map(({ assignment }, index) =>
      always(assignment, target) && !growthCallBetween(growthCalls, assignment, target)
        ? trims[index]?.size
        : null,
    )
    .filter((size) => typeof size === "number");
  return {
    call,
    trimmed: Boolean(last),
    size: caps.length > 0 ? Math.min(...caps) : null,
  };
}

function statementList(node) {
  return node?.type === "BlockStatement" || node?.type === "Program" || node?.type === "SwitchCase"
    ? node
    : null;
}

function listStatements(list) {
  return list.type === "SwitchCase" ? list.consequent : list.body;
}

// Returns the direct statement in `list` that contains `node`, unless a function boundary
// makes the read callable before the write being judged.
function containingStatement(node, list) {
  let current = node;
  while (current.parent && current.parent !== list) {
    if (/Function/.test(current.parent.type)) return null;
    current = current.parent;
  }
  return current.parent === list ? current : null;
}

function runsBeforeInList(statement, later, list) {
  const statements = listStatements(list);
  const containing = containingStatement(later, list);
  return (
    statements.includes(statement) &&
    containing !== null &&
    statements.indexOf(statement) < statements.indexOf(containing)
  );
}

// A first write inside `try` without a catch is transparent to the statements after the
// try: if it does not run, the exception or abrupt completion also skips those statements.
function tryAlways(statement, later) {
  const block = statement.parent;
  const tryStatement = block?.parent;
  if (
    block?.type !== "BlockStatement" ||
    block.body[0] !== statement ||
    tryStatement?.type !== "TryStatement" ||
    tryStatement.block !== block ||
    tryStatement.handler !== null
  ) {
    return false;
  }
  const list = statementList(tryStatement.parent);
  return list !== null && runsBeforeInList(tryStatement, later, list);
}

// True when the assignment is a statement of a statement list that also holds `later`, so
// it runs whenever `later` does. A write inside an `if`, loop or other nested block may not,
// and neither does one before a nested function that may be called before the write. A switch
// case's unbraced consequent is a statement list; a write in another case may not run.
function always(assignment, later) {
  const statement = assignment.parent;
  const list = statement?.type === "ExpressionStatement" ? statementList(statement.parent) : null;
  if (list === null) return false;
  return runsBeforeInList(statement, later, list) || tryAlways(statement, later);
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
