"use strict";

const { beforeWrite } = require("./factory-paths");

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
function atInvocation(context, event, invocations, bindingBlock) {
  let site;
  let { order, scope } = event;
  const callerBlocks = [];
  for (let i = invocations.length - 1; i >= 0; i--) {
    const { fn, call } = invocations[i];
    if (scope.block !== fn) continue;
    // A saved closure sees the final value of its completed block. Reads
    // in earlier initializers keep their own position and loop ancestors.
    if (bindingBlock && invocations[i].completed.includes(bindingBlock)) {
      const end = position(context, bindingBlock, bindingBlock.range[1]);
      // The completed pass supplies the incoming value. Keep the closure's
      // own writes and reads ordered after it, including nested calls.
      return {
        ...event,
        scope: end.scope,
        order: [...end.order, ...order],
        callerBlocks,
        site: bindingBlock,
      };
    }
    site = call;
    const offset = fn.async ? resumedOffset(fn, call, order[0]) : call.range[1] - 0.5;
    if (offset > call.range[1]) callerBlocks.push(call.parent.parent.parent);
    const outer = position(context, call, offset);
    order = [...outer.order, ...order];
    scope = outer.scope;
  }
  return { ...event, order, scope, callerBlocks, site };
}

function replayLoop(body, variable, entries, iterations) {
  if (variable.identifiers.some((name) => inside(body, name))) return;
  // Tracing an alias copied in the previous pass consumes one iteration.
  // A two-element literal cannot supply a third pass through another alias.
  const count = knownLength(body.parent.right);
  if (iterations.filter((loop) => loop === body).length + 1 >= count) return;
  // Replay the preceding iteration between the initializer and the current
  // iteration. Keep the first pass too, since a reset can hide its finding.
  const prior = entries.filter(({ ref }) => inside(body, ref.identifier));
  if (!prior.length) return;
  const replay = prior.map((entry) => ({ ...entry, previous: body, order: [body.range[0]] }));
  const split = entries.indexOf(prior.at(-1)) + 1;
  return [...entries.slice(0, split), ...replay, ...entries.slice(split)];
}

function inside(body, node) {
  return body.range[0] <= node.range[0] && node.range[1] <= body.range[1];
}

// Count only iterations guaranteed by literal elements, including holes.
function knownLength(array) {
  let count = 0;
  const pending = [array];
  while (pending.length) {
    for (const element of pending.pop().elements) {
      if (element?.type !== "SpreadElement") count++;
      else if (element.argument.type === "ArrayExpression") pending.push(element.argument);
    }
  }
  return count;
}

// A direct synchronous invocation propagates a throw to the loop. Stop
// looking at the first branch or return that could bypass the throw.
function throwsImmediately(expr) {
  if (expr?.type !== "CallExpression") return false;
  const fn = expr.callee;
  if (!["ArrowFunctionExpression", "FunctionExpression"].includes(fn.type) || !immediate(fn))
    return false;
  if (fn.body.type !== "BlockStatement") return false;
  for (const stmt of fn.body.body) {
    if (stmt.type === "ThrowStatement") return true;
    if (!["ExpressionStatement", "VariableDeclaration"].includes(stmt.type)) break;
  }
  return false;
}

function permitsReplay(stmt) {
  if (stmt.type === "ExpressionStatement") return !throwsImmediately(stmt.expression);
  return (
    stmt.type === "VariableDeclaration" &&
    !stmt.declarations.some((decl) => throwsImmediately(decl.init))
  );
}

// Limit replay to a known second iteration with straight-line fallthrough.
function repeatedBody(body) {
  const loop = body.parent;
  return (
    body.type === "BlockStatement" &&
    loop.right.type === "ArrayExpression" &&
    body.body.every(permitsReplay)
  );
}

function* replayedWrites(ancestors, variable, entries, iterations) {
  // A header assignment replaces the value carried from any enclosing pass.
  for (const body of ancestors.slice().reverse()) {
    const loop = body.parent;
    if (loop?.type !== "ForOfStatement" || loop.body !== body) continue;
    if (variable.references.some((ref) => ref.isWrite() && inside(loop.left, ref.identifier)))
      return;
    if (!repeatedBody(body)) continue;
    const replay = replayLoop(body, variable, entries, iterations);
    if (replay) yield replay;
  }
}

// An alias on the RHS must use the same pass as the write that selected it.
function* inIteration(ref, previous, iterations) {
  if (previous) iterations.push(previous);
  try {
    yield ref;
  } finally {
    if (previous) iterations.pop();
  }
}

module.exports = { immediate, position, compare, atInvocation, inIteration, replayedWrites };
