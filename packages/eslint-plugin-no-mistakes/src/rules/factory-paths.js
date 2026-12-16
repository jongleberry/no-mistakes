"use strict";

const { binding, key, unwrap } = require("./local-policy");

// Only select a branch when the guard reads an unchanged parameter directly.
function guard(context, fn, args, test) {
  const negated = test.type === "UnaryExpression" && test.operator === "!";
  const id = negated ? test.argument : test;
  if (id.type === "Literal") return Boolean(id.value) !== negated;
  if (id.type !== "Identifier") return;
  const variable = binding(context, id);
  const index = fn.params.findIndex((param) => variable?.identifiers.includes(param));
  if (index < 0 || variable.references.some((ref) => ref.isWrite())) return;
  if (args.slice(0, index).some((arg) => arg.type === "SpreadElement")) return;
  const argument = unwrap(args[index]);
  if (argument?.type === "Literal") return Boolean(argument.value) !== negated;
}

// A return in a try or catch transfers control into its finalizer. Returns
// inside that same finalizer can still bypass a later assignment there.
function exitBoundary(exit, fn, offset) {
  for (let node = exit; node !== fn; node = node.parent) {
    const cleanup = node.parent.finalizer;
    if (cleanup && cleanup.range[0] <= offset && offset <= cleanup.range[1])
      return node === cleanup ? cleanup : null;
  }
  return fn.body;
}

// Only direct returns and simple guards in straight-line blocks can prove
// whether an immediate function reaches a later write.
function beforeWrite(context, fn, exits, site, status) {
  const offset = site.range[0];
  for (let node = site; node !== fn; node = node.parent) {
    const branch = node.parent;
    if (branch.type !== "IfStatement" || node === branch.test) continue;
    const taken = guard(context, fn, fn.parent.arguments, branch.test);
    if (taken === undefined) status = "uncertain";
    else if (taken !== (node === branch.consequent)) return "skipped";
  }
  for (const exit of exits) {
    if (exit.range[1] > offset) continue;
    const boundary = exitBoundary(exit, fn, offset);
    if (!boundary) continue;
    if (unconditional(exit, boundary, false)) return "skipped";
    let statement = exit;
    if (exit.parent.type === "BlockStatement" && exit.parent.body.length === 1)
      statement = exit.parent;
    const branch = statement.parent;
    const taken =
      branch.type === "IfStatement" && unconditional(branch, boundary, false)
        ? guard(context, fn, fn.parent.arguments, branch.test)
        : undefined;
    if (taken === undefined) status = "uncertain";
    else if (taken === (branch.consequent === statement)) return "skipped";
  }
  return status;
}

// Plain blocks and a try with straight-line cleanup preserve a direct return.
function unconditional(exit, body, direct) {
  let block = exit.parent;
  while (block !== body && block.type === "BlockStatement") {
    const parent = block.parent;
    if (
      direct &&
      parent.type === "TryStatement" &&
      parent.block === block &&
      !parent.handler &&
      parent.finalizer?.body.every((stmt) => stmt.type === "ExpressionStatement")
    ) {
      block = parent.parent;
    } else block = parent;
  }
  return block === body;
}

function reachesExit(entry, { fn, exit, skipped }) {
  if (!exit || entry.scope.block !== fn) return true;
  const offset = entry.ref.identifier.range[0];
  return (
    offset <= exit.range[1] && !skipped.some(({ range }) => range[0] <= offset && offset < range[1])
  );
}

function selectedReturn(context, fn, args, exits, skipped, direct) {
  for (const exit of exits) {
    if (exits.length === 1 && unconditional(exit, fn.body, direct)) return exit;
    let statement = exit;
    if (exit.parent.type === "BlockStatement" && exit.parent !== fn.body) statement = exit.parent;
    if (statement === exit && exit.parent === fn.body) return exit;
    const branch = statement.parent;
    if (branch.type !== "IfStatement" || branch.parent !== fn.body) return;
    if (statement !== exit && statement.body.length !== 1) return;
    const taken = guard(context, fn, args, branch.test);
    if (taken === undefined) return;
    const omitted = taken ? branch.alternate : branch.consequent;
    if (omitted) skipped.push(omitted);
    if (taken === (statement === branch.consequent)) return exit;
  }
}

// A direct synchronous helper with one simple assignment can establish a
// reset. A reference to the helper or a possible conditional call cannot.
function resets(context, call, variable, operator) {
  if (call.type !== "CallExpression" || call.optional || call.callee.type !== "Identifier")
    return false;
  const helper = binding(context, call.callee);
  if (
    !helper ||
    helper.defs.length !== 1 ||
    helper.references.some((ref) => ref.isWrite() && !ref.init)
  )
    return false;
  const def = helper.defs[0];
  if (def.type === "Variable" && def.node.id.type !== "Identifier") return false;
  const fn = def.type === "FunctionName" ? def.node : def.node.init;
  if (
    !["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"].includes(fn?.type) ||
    fn.generator ||
    fn.async
  )
    return false;
  const body = fn.body;
  const write =
    body.type === "BlockStatement" && body.body.length === 1 ? body.body[0].expression : body;
  return (
    write?.type === "AssignmentExpression" &&
    write.operator === "=" &&
    write.left.type === "Identifier" &&
    binding(context, write.left) === variable &&
    write.right.type === "Literal" &&
    (operator === "??=" ? write.right.value == null : !write.right.value)
  );
}

function resetBefore(context, assignment, variable) {
  const statement = assignment.parent;
  const block = statement.parent;
  if (statement.type !== "ExpressionStatement" || block.type !== "BlockStatement") return false;
  // A later call could restore the binding. Only trust the adjacent call.
  const earlier = block.body[block.body.indexOf(statement) - 1];
  return (
    earlier?.type === "ExpressionStatement" &&
    resets(context, earlier.expression, variable, assignment.operator)
  );
}

// A property assignment does not appear among writes to the binding.
// Only a straight-line replacement proves the new member origin.
function cleanupMember(context, variable, block, read, fallback, installed) {
  let result = installed ? "fallback" : "prior";
  let current;
  const [member] = read.path;
  if (!read.path.length || member?.call) return result;
  const start = installed ? fallback.range[1] : block.range[0];
  for (const { identifier } of variable.references) {
    if (identifier.range[0] < start || identifier.range[1] > block.range[1]) continue;
    const access = identifier.parent;
    if (access.type !== "MemberExpression" || access.object !== identifier) continue;
    const write = access.parent;
    if (
      !(write.type === "AssignmentExpression" && write.left === access) &&
      !(write.argument === access && ["delete", "++", "--"].includes(write.operator))
    )
      continue;
    const timing = read.memberTiming(write);
    if (timing.status === "skipped" || (!read.previous && !timing.before)) continue;
    const name = key(context, access);
    // An existing callable survives both nullish and falsy fallbacks.
    if (["??=", "||="].includes(write.operator)) continue;
    if (name != null && member != null && name !== member) continue;
    result =
      timing.status === "reached" &&
      name != null &&
      name === member &&
      write.operator === "=" &&
      write.parent.type === "ExpressionStatement" &&
      write.parent.parent === block
        ? { memberWrite: true, identifier, writeExpr: write.right }
        : "unknown";
    // A definite overwrite before this call supersedes the previous pass.
    if (timing.before) current = result;
  }
  return read.previous ? (current ?? result) : result;
}

module.exports = { cleanupMember, beforeWrite, reachesExit, selectedReturn, resetBefore };
