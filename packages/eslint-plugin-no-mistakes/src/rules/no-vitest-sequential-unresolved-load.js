"use strict";

const { unwrapSequence } = require("./async-ast");
const { patternExport } = require("./ast-property-name");
const { isUnresolved, moduleLoad } = require("./module-load");
const {
  bindingRoot,
  constInit,
  hasLocalMemberInitializer,
  isModuleExecutionScope,
  patternTests,
} = require("./no-vitest-sequential-ast");
const { resolveVariable } = require("./test-no-shared-state-aliases");

function constDestructureInitializer(node, context, seen) {
  if (node?.type !== "Identifier") return null;
  const variable = resolveVariable(node, context);
  if (!isModuleExecutionScope(variable?.scope?.variableScope) || seen.has(variable)) return null;
  const def = variable.defs.length === 1 ? variable.defs[0] : null;
  if (
    def?.type !== "Variable" ||
    def.node?.id?.type !== "ObjectPattern" ||
    def.node.parent?.kind !== "const" ||
    (patternExport(def.node.id, node.name) !== "default" &&
      !patternTests(def.node.id).some((entry) => entry.local.name === node.name))
  )
    return null;
  seen.add(variable);
  return def.node.init;
}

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
  const init =
    constInit(current, context, seen) ?? constDestructureInitializer(current, context, seen);
  return init ? unresolvedSequentialLoad(init, context, seen) : false;
}

module.exports = { unresolvedSequentialLoad };
