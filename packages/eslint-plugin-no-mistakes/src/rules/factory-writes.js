"use strict";

const {
  deferredValue,
  protectedFallback,
  sameImport,
  returnedCleanup,
  alwaysTruthy,
} = require("./factory-cleanup");
const { binding } = require("./local-policy");
const { reachesExit, resetBefore } = require("./factory-paths");

const { immediate, position, compare, atInvocation, replayedWrites } = require("./factory-timing");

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

// Resolve the incoming value where it was copied, before projecting the
// closure onto a later invocation. A subsequent initialization cannot prove it.
function immutableFunction(context, value) {
  // Each alias must already be initialized at its own read. The decreasing
  // source offsets also bound the walk without recursion or a visited set.
  while (value.type === "Identifier") {
    const source = binding(context, value);
    if (source?.defs.length !== 1) return false;
    if (source.references.some((ref) => ref.isWrite() && !ref.init)) return false;
    const def = source.defs[0];
    if (def.type === "FunctionName") return def.node.type === "FunctionDeclaration";
    if (
      def.type !== "Variable" ||
      def.parent.kind !== "const" ||
      def.node.id.type !== "Identifier" ||
      def.node.range[1] > value.range[0] ||
      !def.node.init
    )
      return false;
    value = def.node.init;
  }
  return ["ArrowFunctionExpression", "FunctionExpression"].includes(value.type);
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
  if (value.type === "Identifier")
    return (
      prior.status === "reached" &&
      // A write in another closure may be absent from this invocation's entries.
      variable.references.every(
        (write) => !write.isWrite() || write === ref || write === prior.ref,
      ) &&
      immutableFunction(context, value) &&
      definite(prior.ref, context.sourceCode.getAncestors(assignment))
    );
  if (
    value.type === "Literal" &&
    (assignment.operator === "??=" ? value.value != null : Boolean(value.value))
  )
    return definite(prior.ref, context.sourceCode.getAncestors(assignment));
  return alwaysTruthy(value) && definite(prior.ref, context.sourceCode.getAncestors(assignment));
}

function* reachingWrites(context, variable, id, cache, returns, request) {
  const { live, invocations, iterations, path } = request;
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
  const read = atInvocation(context, use, invocations, variable.scope.block);
  read.path = path;
  read.beforeRead = (write) => {
    const event = position(context, write, write.range[1]);
    const end = atInvocation(context, event, invocations, variable.scope.block);
    return end.scope !== read.scope || compare(end.order, read.order) < 0;
  };
  const entries = invocations.length
    ? original
        .filter(
          (entry) =>
            visible(use.scope, entry.scope) &&
            invocations.every((frame) => reachesExit(entry, frame)),
        )
        .map((entry) => atInvocation(context, entry, invocations, variable.scope.block))
        .sort((a, b) => compare(b.order, a.order))
    : original.filter((entry) => visible(use.scope, entry.scope));
  const ancestors = [...context.sourceCode.getAncestors(id), ...read.callerBlocks];
  yield* candidates(entries, read, live, context, ancestors, variable, iterations);
  const site = read.site ?? id;
  const callers = context.sourceCode.getAncestors(site);
  for (const replay of replayedWrites(callers, variable, entries, iterations)) {
    yield* candidates(
      replay,
      read,
      live,
      context,
      [...ancestors, ...callers],
      variable,
      iterations,
    );
  }
}

function* candidates(entries, read, live, context, ancestors, variable, iterations) {
  for (const [index, { ref, order, scope, previous }] of entries.entries()) {
    // Named exports are live bindings. A deferred body may also read an
    // enclosing binding initialized after the function was defined.
    const future = compare(order, read.order) > 0;
    if (future && !live && scope === read.scope) continue;
    const prior = entries[index + 1];
    if (entries[index].status === "uncertain") {
      if (sameImport(context, variable, ref, prior)) yield ref;
      return;
    }
    const deferred = !live && scope !== read.scope;
    const cleanup = protectedFallback(context, ref.writeExpr.parent, prior, variable, deferred);
    if (cleanup && deferred) {
      const value = deferredValue(context, variable, read, entries, index, cleanup);
      if (value) yield value;
      return;
    }
    if (cleanup === "preserved") yield prior.ref;
    if (cleanup && cleanup !== "active") return;
    if (["??=", "||="].includes(ref.writeExpr.parent.operator)) {
      const result = returnedCleanup(
        context,
        variable,
        previous ? { ...read, previous } : read,
        ref.writeExpr.parent,
        live,
        prior,
        definite,
      );
      if (result === "unknown") return;
      if (result === "prior") continue;
      if (result === "fallback" || result?.memberWrite) {
        yield* inIteration(result === "fallback" ? ref : result, previous, iterations);
        return;
      }
    }
    if (!cleanup && skippedFallback(entries, index, context, variable)) continue;
    yield* inIteration(ref, previous, iterations);
    if (cleanup) return;
    if (future && !live) continue;
    if (definite(ref, ancestors)) return;
  }
  // Only fall back to a hoisted function or import if no write replaced it.
  yield null;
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

module.exports = { reachingWrites };
