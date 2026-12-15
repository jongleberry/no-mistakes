"use strict";

const { binding, unwrap } = require("./local-policy");

// Only select a branch when the guard reads an unchanged parameter directly.
function guard(context, fn, call, test) {
  const negated = test.type === "UnaryExpression" && test.operator === "!";
  const id = negated ? test.argument : test;
  if (id.type !== "Identifier") return;
  const variable = binding(context, id);
  const index = fn.params.findIndex((param) => variable?.identifiers.includes(param));
  if (index < 0 || variable.references.some((ref) => ref.isWrite())) return;
  if (call.arguments.slice(0, index).some((arg) => arg.type === "SpreadElement")) return;
  const argument = unwrap(call.arguments[index]);
  if (argument?.type === "Literal") return Boolean(argument.value) !== negated;
}

function selectedReturn(context, fn, call, exits) {
  for (const exit of exits) {
    let statement = exit;
    if (exit.parent.type === "BlockStatement" && exit.parent !== fn.body) statement = exit.parent;
    if (statement === exit && exit.parent === fn.body) return exit;
    const branch = statement.parent;
    if (branch.type !== "IfStatement" || branch.parent !== fn.body) return;
    if (statement !== exit && statement.body.length !== 1) return;
    const taken = guard(context, fn, call, branch.test);
    if (taken === undefined) return;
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

module.exports = { selectedReturn, resetBefore };
