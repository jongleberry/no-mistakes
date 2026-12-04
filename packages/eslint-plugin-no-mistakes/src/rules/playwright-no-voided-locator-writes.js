"use strict";

const { unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");

function assignedAfterBinding(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function memberWritten(variable, member) {
  return variable.references.some((reference) => {
    const access = reference.identifier.parent;
    if (access?.type !== "MemberExpression" || access.object !== reference.identifier) return false;
    const assignment = access.parent;
    if (assignment?.type !== "AssignmentExpression" || assignment.left !== access) return false;
    if (access.computed) return true;
    return access.property.name === member;
  });
}

function stableAlias(reference, context) {
  const declarator = reference.identifier.parent;
  const init = unwrapExpression(declarator?.init);
  if (
    reference.isWrite() ||
    declarator?.type !== "VariableDeclarator" ||
    init !== reference.identifier ||
    declarator.id.type !== "Identifier" ||
    declarator.parent?.type !== "VariableDeclaration" ||
    declarator.parent.kind !== "const"
  ) {
    return null;
  }
  const alias = resolveVariable(declarator.id, context);
  return alias && !assignedAfterBinding(alias) ? alias : null;
}

function stableSource(variable, context) {
  const def = variable.defs.length === 1 ? variable.defs[0] : null;
  if (
    !def ||
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    def.node?.id?.type !== "Identifier" ||
    assignedAfterBinding(variable)
  ) {
    return null;
  }
  return resolveVariable(unwrapExpression(def.node.init), context);
}

function propertyAssigned(variable, member, context, seen = new Set()) {
  if (!variable || seen.has(variable)) return false;
  seen.add(variable);
  if (memberWritten(variable, member)) return true;
  for (const reference of variable.references) {
    const alias = stableAlias(reference, context);
    if (alias && propertyAssigned(alias, member, context, seen)) return true;
  }
  return propertyAssigned(stableSource(variable, context), member, context, seen);
}

module.exports = { assignedAfterBinding, propertyAssigned };
