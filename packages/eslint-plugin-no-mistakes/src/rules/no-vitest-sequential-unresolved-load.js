"use strict";

const { unwrapSequence } = require("./async-ast");
const { isUnresolved, moduleLoad } = require("./module-load");
const { resolveVariable } = require("./test-no-shared-state-aliases");

function unresolvedSequentialLoad(node, context, seen = new Set()) {
  let current = unwrapSequence(node);
  while (current?.type === "MemberExpression" || current?.type === "CallExpression") {
    if (current.type === "MemberExpression") {
      current = unwrapSequence(current.object);
    } else {
      const load = moduleLoad(current, context);
      if (load) return isUnresolved(load);
      current = unwrapSequence(current.callee);
    }
  }
  if (isUnresolved(moduleLoad(current, context))) return true;
  if (current?.type !== "Identifier") return false;
  const variable = resolveVariable(current, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (
    !def ||
    seen.has(variable) ||
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    !def.node?.init
  ) {
    return false;
  }
  seen.add(variable);
  return unresolvedSequentialLoad(def.node.init, context, seen);
}

module.exports = { unresolvedSequentialLoad };
