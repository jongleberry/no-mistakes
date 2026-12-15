"use strict";

const { beforeWrite, reachesExit, resetBefore } = require("./factory-paths");

function immediate(fn) {
  return (
    fn.parent?.type === "CallExpression" && fn.parent.callee === fn && !fn.generator && !fn.async
  );
}

// Sort body events after the arguments but before the call returns. Preserve
// source order inside each invocation, including nested immediate functions.
function position(context, node, offset, returns) {
  let status = "reached";
  const order = [offset];
  let scope = context.sourceCode.getScope(node).variableScope;
  while (immediate(scope.block)) {
    const fn = scope.block;
    const exits = returns?.get(fn);
    if (
      returns &&
      status !== "skipped" &&
      (exits ||
        context.sourceCode.getAncestors(node).some((parent) => parent.parent?.finalizer === parent))
    )
      status = beforeWrite(context, fn, exits ?? [], node, status);
    node = fn.parent;
    order.unshift(fn.parent.range[1] - 0.5);
    scope = scope.upper.variableScope;
  }
  return { order, scope, status };
}

function compare(a, b) {
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return a.length - b.length;
}

function visible(scope, owner) {
  for (let current = scope; current; current = current.upper) {
    if (current === owner) return true;
  }
  return false;
}

// A straight-line write replaces earlier candidates. Stop at conditional
// boundaries, including an invocation that is itself conditional.
function definite(ref, ancestors) {
  let current = ref.writeExpr.parent;
  if (current.type === "VariableDeclarator") current = current.parent;
  else if (current.type !== "AssignmentExpression" || current.operator !== "=") return false;
  while (current.parent) {
    const parent = current.parent;
    if (parent.type === "Program" || parent.type === "BlockStatement") {
      if (ancestors.includes(parent)) return true;
      if (
        parent.type === "BlockStatement" &&
        ["BlockStatement", "Program"].includes(parent.parent.type)
      ) {
        current = parent;
        continue;
      }
      if (parent.parent?.finalizer === parent) {
        current = parent.parent;
        continue;
      }
      if (!immediate(parent.parent)) return false;
      current = parent.parent.parent;
    } else if (parent.type === "ArrowFunctionExpression" && immediate(parent)) {
      current = parent.parent;
    } else if (
      parent.type === "ExpressionStatement" ||
      parent.type === "ExportNamedDeclaration" ||
      parent.type === "SequenceExpression" ||
      (parent.type === "CallExpression" && !parent.optional)
    ) {
      current = parent;
    } else return false;
  }
  return false;
}

// An unconditional await defers a captured read past the caller's next
// synchronous assignments. Stop before any statement that might suspend.
function resumedOffset(fn, call, positionInBody) {
  const declaration = call.parent.parent;
  const block = declaration.parent;
  const cutoff = call.range[1] - 0.5;
  if (
    fn.body.type !== "BlockStatement" ||
    call.parent.init !== call ||
    declaration.declarations?.length !== 1 ||
    !Array.isArray(block.body) ||
    !fn.body.body.some(
      (stmt) => stmt.expression?.type === "AwaitExpression" && stmt.range[1] <= positionInBody,
    )
  )
    return cutoff;
  let offset = cutoff;
  for (let i = block.body.indexOf(declaration) + 1; i < block.body.length; i++) {
    const expr = block.body[i].expression;
    if (
      expr?.type !== "AssignmentExpression" ||
      expr.left.type !== "Identifier" ||
      !["Identifier", "Literal", "ArrowFunctionExpression"].includes(expr.right.type)
    )
      break;
    offset = expr.range[1];
  }
  return offset;
}

// Place both reads and writes inside their active calls. Walking the
// frames from inside out keeps repeated calls to the same wrapper distinct.
function atInvocation(context, event, invocations) {
  let { order, scope } = event;
  const callerBlocks = [];
  for (let i = invocations.length - 1; i >= 0; i--) {
    const { fn, call } = invocations[i];
    if (scope.block !== fn) continue;
    const offset = fn.async ? resumedOffset(fn, call, order[0]) : call.range[1] - 0.5;
    if (offset > call.range[1]) callerBlocks.push(call.parent.parent.parent);
    const outer = position(context, call, offset);
    order = [...outer.order, ...order];
    scope = outer.scope;
  }
  return { ...event, order, scope, callerBlocks };
}

// A protected write can be bypassed by a throw. Only trust a first,
// simple literal reset when deciding that a cleanup fallback runs.
function protectedFallback(context, assignment, previous) {
  if (!["??=", "||="].includes(assignment.operator) || !previous) return;
  for (const block of context.sourceCode.getAncestors(assignment)) {
    const owner = block.parent;
    if (owner?.finalizer !== block) continue;
    const prior = previous.ref.writeExpr;
    if (prior.range[0] < owner.range[0] || prior.range[0] >= block.range[0]) continue;
    const write = prior.parent;
    if (
      owner.handler ||
      block.body[0]?.expression !== assignment ||
      write.operator !== "=" ||
      write.left.type !== "Identifier" ||
      owner.block.body[0]?.expression !== write ||
      prior.type !== "Literal"
    )
      return "uncertain";
    return (assignment.operator === "??=" ? prior.value == null : !prior.value)
      ? "active"
      : "inactive";
  }
}

function skippedFallback(entries, index, context, variable) {
  const { ref, scope } = entries[index];
  const assignment = ref.writeExpr.parent;
  if (!["??=", "||="].includes(assignment.operator)) return false;
  const prior = entries[index + 1];
  if (
    !prior ||
    prior.scope !== scope ||
    !["VariableDeclarator", "AssignmentExpression"].includes(prior.ref.identifier.parent.type)
  )
    return false;
  const value = prior.ref.writeExpr;
  if (resetBefore(context, assignment, variable)) return false;
  if (
    value.type === "Literal" &&
    (assignment.operator === "??=" ? value.value != null : Boolean(value.value))
  )
    return definite(prior.ref, context.sourceCode.getAncestors(assignment));
  return (
    [
      "FunctionExpression",
      "ArrowFunctionExpression",
      "ObjectExpression",
      "ArrayExpression",
    ].includes(value.type) && definite(prior.ref, context.sourceCode.getAncestors(assignment))
  );
}

function* reachingWrites(context, variable, id, cache, returns, live, invocations, iterations) {
  if (!cache.has(variable)) {
    const entries = variable.references
      .filter((ref) => ref.writeExpr)
      .map((ref) => ({
        ref,
        ...position(context, ref.identifier, ref.writeExpr.range[1], returns),
      }))
      .filter((entry) => entry.status !== "skipped");
    cache.set(
      variable,
      entries.sort((a, b) => compare(b.order, a.order)),
    );
  }
  const original = cache.get(variable);
  const use = position(context, id, id.range[0]);
  const read = atInvocation(context, use, invocations);
  const entries = invocations.length
    ? original
        .filter(
          (entry) =>
            visible(use.scope, entry.scope) &&
            invocations.every((frame) => reachesExit(entry, frame)),
        )
        .map((entry) => atInvocation(context, entry, invocations))
        .sort((a, b) => compare(b.order, a.order))
    : original.filter((entry) => visible(use.scope, entry.scope));
  const ancestors = [...context.sourceCode.getAncestors(id), ...read.callerBlocks];
  yield* candidates(entries, read, live, context, ancestors, variable, iterations);
  const site = invocations[0]?.call ?? id;
  const body = context.sourceCode.getAncestors(site).findLast(repeatedBody);
  if (
    !body ||
    variable.identifiers.some((name) => inside(body, name)) ||
    variable.references.some((ref) => ref.isWrite() && inside(body.parent.left, ref.identifier))
  )
    return;
  // Tracing an alias copied in the previous pass consumes one iteration.
  // A two-element literal cannot supply a third pass through another alias.
  const count = body.parent.right.elements.filter((item) => item?.type !== "SpreadElement").length;
  if (iterations.filter((loop) => loop === body).length + 1 >= count) return;
  // Replay the preceding iteration between the initializer and the current
  // iteration. Keep the first pass too, since a reset can hide its finding.
  const prior = entries.filter(({ ref }) => inside(body, ref.identifier));
  if (!prior.length) return;
  const replay = prior.map((entry) => ({ ...entry, previous: body, order: [body.range[0]] }));
  const split = entries.indexOf(prior.at(-1)) + 1;
  yield* candidates(
    [...entries.slice(0, split), ...replay, ...entries.slice(split)],
    read,
    live,
    context,
    [...ancestors, ...context.sourceCode.getAncestors(site)],
    variable,
    iterations,
  );
}

function inside(body, node) {
  return body.range[0] <= node.range[0] && node.range[1] <= body.range[1];
}

// Limit replay to a known second iteration with straight-line fallthrough.
function repeatedBody(body) {
  const loop = body.parent;
  return (
    body.type === "BlockStatement" &&
    loop.type === "ForOfStatement" &&
    loop.right.type === "ArrayExpression" &&
    body.body.every((stmt) => ["ExpressionStatement", "VariableDeclaration"].includes(stmt.type))
  );
}

function* candidates(entries, read, live, context, ancestors, variable, iterations) {
  for (const [index, { ref, order, scope, previous }] of entries.entries()) {
    // Named exports are live bindings. A deferred body may also read an
    // enclosing binding initialized after the function was defined.
    const future = compare(order, read.order) > 0;
    if (future && !live && scope === read.scope) continue;
    if (entries[index].status === "uncertain") return;
    const cleanup = protectedFallback(context, ref.writeExpr.parent, entries[index + 1]);
    if (cleanup) {
      if (cleanup === "active") yield ref;
      return;
    }
    if (skippedFallback(entries, index, context, variable)) continue;
    if (previous) iterations.push(previous);
    try {
      yield ref;
    } finally {
      if (previous) iterations.pop();
    }
    if (future && !live) continue;
    if (definite(ref, ancestors)) return;
  }
  // Only fall back to a hoisted function or import if no write replaced it.
  yield null;
}

module.exports = { reachingWrites };
