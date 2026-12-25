"use strict";

const { unwrapExpression } = require("./async-ast");
const { findVariable } = require("./async-target-bindings");

// Each name of a function with the scope that declares it. `const run = function inner() {}`
// has two: other code uses `run`, and only the function itself sees `inner`.
function bindings(fn, context) {
  const scope = context.sourceCode.getScope(fn);
  const names =
    fn.type === "FunctionDeclaration"
      ? [[fn.id, scope.upper]]
      : [
          [fn.id, scope],
          [fn.parent.id, context.sourceCode.getScope(fn.parent)],
        ];
  return names
    .filter(([id]) => id?.type === "Identifier")
    .map(([id, from]) => findVariable(from, id.name));
}

// Finds every place that runs a function which a hook, a suite or a test registers.
function createFunctionUses(context, roles) {
  const known = new Map();

  function read(fn) {
    const registered = roles.registrations(fn).filter(({ role }) => role);
    const isRegistered = (identifier) =>
      registered.some(({ call }) =>
        call.arguments.some((argument) => unwrapExpression(argument) === identifier),
      );
    const variables = bindings(fn, context);
    const others = variables
      .flatMap((variable) => variable?.references ?? [])
      .filter(({ identifier, init }) => !init && !isRegistered(identifier))
      .map(({ identifier }) => identifier);
    const calls = others
      .filter((id) => id.parent.type === "CallExpression" && id.parent.callee === id)
      .map(({ parent }) => parent);
    return {
      calls,
      registrations: registered.map(({ call }) => call),
      // Any other use, such as a cast, `run.call(null)` or a list of functions, can run it at a
      // time that this rule does not know. So can the uses of a name that was not found.
      isUnread: calls.length < others.length || variables.includes(null),
    };
  }

  return (fn) => {
    if (!known.has(fn)) known.set(fn, read(fn));
    return known.get(fn);
  };
}

module.exports = { createFunctionUses };
