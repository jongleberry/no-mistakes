"use strict";

const { unwrapSequence } = require("./async-ast");
const { isUnresolved, moduleLoad } = require("./module-load");
const { bindingRoot, constInit, hasLocalMemberInitializer } = require("./no-vitest-sequential-ast");

function unresolvedSequentialLoad(node, context, seen = new Set()) {
  if (hasLocalMemberInitializer(bindingRoot(node), context)) return false;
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
  const init = constInit(current, context, seen);
  return init ? unresolvedSequentialLoad(init, context, seen) : false;
}

module.exports = { unresolvedSequentialLoad };
