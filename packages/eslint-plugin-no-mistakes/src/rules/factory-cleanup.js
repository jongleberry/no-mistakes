"use strict";

const { position, compare } = require("./factory-timing");
const { cleanupMember, resetBefore } = require("./factory-paths");
const { binding, imported } = require("./local-policy");

// Only a single synchronous call in the same statement list fixes the
// position of a deferred read. Escapes and conditional calls give no order.
function directCall(context, id, block) {
  const variable = binding(context, id);
  const reads = variable?.references.filter((ref) => !ref.init);
  if (reads?.length !== 1 || reads[0].isWrite()) return;
  const name = reads[0].identifier;
  const call = name.parent;
  if (
    call.type === "CallExpression" &&
    call.callee === name &&
    !call.optional &&
    call.parent.type === "ExpressionStatement" &&
    call.parent.parent === block
  )
    return call;
}

function simpleWrites(variable, count) {
  const writes = variable.references.filter((ref) => ref.isWrite());
  return (
    writes.length === count &&
    writes[0].init &&
    writes[0].identifier.parent.id === writes[0].identifier &&
    writes[0].identifier.parent.parent.kind === "let"
  );
}

// Only project a direct read across a single reset and its fallback.
function deferredValue(context, variable, read, entries, index, cleanup) {
  const fn = read.scope.block;
  if (
    fn.type !== "FunctionDeclaration" ||
    !fn.id ||
    fn.async ||
    fn.generator ||
    !simpleWrites(variable, 3) ||
    entries.length !== 3 ||
    index !== 0
  )
    return;
  const [fallback, reset, initial] = entries;
  const call = directCall(context, fn.id, fn.parent);
  if (
    !call ||
    !initial.ref.init ||
    initial.ref.writeExpr.parent.parent.parent !== fn.parent ||
    initial.order[0] >= call.range[0]
  )
    return;
  if (call.range[1] < reset.order[0]) return initial.ref;
  if (call.range[0] <= fallback.order[0]) return;
  if (cleanup === "active") return fallback.ref;
  if (cleanup === "preserved") return reset.ref;
}

function importedValue(context, value) {
  if (value.type !== "Identifier") return;
  const variable = binding(context, value);
  if (variable?.defs.length === 1 && imported(variable.defs[0])) return variable;
}

// With just the initializer and a guarded copy of the same import, taking
// or skipping the copy cannot change the origin.
function sameImport(context, variable, ref, prior) {
  const write = ref.writeExpr.parent;
  const origin = importedValue(context, ref.writeExpr);
  return (
    origin &&
    write.operator === "=" &&
    write.left === ref.identifier &&
    prior?.ref.init &&
    prior.ref.identifier.parent.id === prior.ref.identifier &&
    simpleWrites(variable, 2) &&
    importedValue(context, prior.ref.writeExpr) === origin
  );
}

function alwaysTruthy(value) {
  return [
    "FunctionExpression",
    "ArrowFunctionExpression",
    "ObjectExpression",
    "ArrayExpression",
  ].includes(value.type);
}

// A closure returned from try is constructed before cleanup. Its write
// matters only when the caller invokes it before reading the binding.
function returnedCleanup(context, variable, read, fallback, live, prior, definite) {
  const block = fallback.parent.parent;
  const owner = block.parent;
  if (owner?.finalizer !== block) return;
  const fn = owner.parent.parent;
  const declaration = fn?.parent?.parent;
  if (
    declaration?.type !== "VariableDeclarator" ||
    declaration.id.type !== "Identifier" ||
    declaration.init !== fn.parent ||
    fn.parent.callee !== fn
  )
    return;
  const exit = owner.block.body[0];
  if (exit?.type !== "ReturnStatement") return;
  const closure = exit.argument;
  if (closure?.type !== "ArrowFunctionExpression" && closure?.type !== "FunctionExpression") return;
  const writes = variable.references.filter(
    (ref) =>
      ref.isWrite() &&
      closure.range[0] <= ref.identifier.range[0] &&
      ref.identifier.range[1] <= closure.range[1],
  );
  if (!writes.length) return;
  // Pick the value *before* accounting for the returned callback. A
  // skipped fallback keeps the incoming import even if the RHS differs.
  const incoming = prior?.ref.writeExpr;
  if (
    !incoming ||
    prior.status !== "reached" ||
    !definite(prior.ref, context.sourceCode.getAncestors(fallback))
  )
    return "unknown";
  const source = importedValue(context, incoming);
  if (!source && !alwaysTruthy(incoming) && incoming.type !== "Literal") return "unknown";
  const installed =
    resetBefore(context, fallback, variable) ||
    (incoming.type === "Literal" &&
      (fallback.operator === "??=" ? incoming.value == null : !incoming.value));
  const result = cleanupMember(context, variable, block, read, fallback, installed);
  const origin = installed ? importedValue(context, fallback.right) : source;
  const keptObject = result.memberWrite && alwaysTruthy(installed ? fallback.right : incoming);
  if ((origin || keptObject) && simpleWrites(variable, 3)) {
    const body = closure.body;
    const only =
      body.type === "BlockStatement" && body.body.length === 1 ? body.body[0].expression : body;
    if (
      only?.left === writes[0].identifier &&
      ((keptObject && ["??=", "||="].includes(only.operator)) ||
        (origin &&
          (only.operator === fallback.operator ||
            (only.operator === "=" && importedValue(context, only.right) === origin))))
    )
      return result;
  }
  return resetBeforeRead(context, declaration, read, live) ? "unknown" : result;
}

function resetBeforeRead(context, declaration, read, live) {
  if (!binding(context, declaration.id)?.references.some((ref) => !ref.init)) return false;
  const call = directCall(context, declaration.id, declaration.parent.parent);
  if (live || !call || read.previous) return true;
  const reset = position(context, call, call.range[1]);
  if (reset.scope === read.scope) return compare(reset.order, read.order) < 0;
  const reader = read.scope.block;
  if (reader.type !== "FunctionDeclaration" || !reader.id || reader.async || reader.generator)
    return true;
  const use = directCall(context, reader.id, declaration.parent.parent);
  if (!use) return true;
  const invocation = position(context, use, use.range[1]);
  return invocation.scope !== reset.scope || compare(reset.order, invocation.order) < 0;
}

// A conditional IIFE or a return before the try can bypass both writes.
function straightLine(owner, variable) {
  const block = variable.identifiers[0]?.parent.parent.parent;
  if (owner.parent === block) return true;
  const fn = owner.parent.parent;
  const call = fn?.parent;
  return (
    owner.parent.body?.[0] === owner &&
    call?.type === "CallExpression" &&
    call.callee === fn &&
    !fn.async &&
    !fn.generator &&
    call.parent.type === "ExpressionStatement" &&
    call.parent.parent === block
  );
}

// A protected write can be bypassed by a throw. Only trust a first,
// simple reset or import when deciding that a cleanup fallback runs.
function protectedFallback(context, assignment, previous, variable, deferred) {
  if (!["??=", "||="].includes(assignment.operator) || !previous) return;
  for (const block of context.sourceCode.getAncestors(assignment)) {
    const owner = block.parent;
    if (owner?.finalizer !== block) continue;
    const prior = previous.ref.writeExpr;
    if (prior.range[0] < owner.range[0] || prior.range[0] >= block.range[0]) continue;
    const write = prior.parent;
    if (
      owner.handler ||
      (deferred && !straightLine(owner, variable)) ||
      block.body[0]?.expression !== assignment ||
      write.operator !== "=" ||
      write.left.type !== "Identifier" ||
      owner.block.body[0]?.expression !== write
    )
      return "uncertain";
    if (
      importedValue(context, prior) &&
      previous.status === "reached" &&
      simpleWrites(variable, 3) &&
      straightLine(owner, variable)
    )
      return "preserved";
    if (prior.type !== "Literal") return "uncertain";
    return (assignment.operator === "??=" ? prior.value == null : !prior.value)
      ? "active"
      : "inactive";
  }
}

module.exports = { alwaysTruthy, deferredValue, protectedFallback, sameImport, returnedCleanup };
