"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { literalString, propertyName } = require("./module-mock-helpers");

const GLOBAL_ROOTS = new Set(["globalThis", "window", "self", "global"]);

function findVariable(sourceCode, identifier) {
  if (!sourceCode?.getScope) return null;
  let scope = sourceCode.getScope(identifier);
  while (scope) {
    const variable = scope.variables.find((candidate) => candidate.name === identifier.name);
    if (variable) return variable;
    scope = scope.upper;
  }
  return null;
}

function hasLocalBinding(identifier, context) {
  const variable = findVariable(context.sourceCode, identifier);
  return Boolean(variable?.defs.some((def) => def.type && def.type !== "ImplicitGlobalVariable"));
}

function isImmutableConst(variable) {
  if (!variable || variable.defs.length !== 1) return false;
  const def = variable.defs[0];
  return (
    def.type === "Variable" &&
    def.parent?.kind === "const" &&
    !variable.references.some((ref) => ref.isWrite() && !ref.init)
  );
}

function memberKey(member, resolveName) {
  if (!member.computed) return propertyName(member.property);
  const literal = literalString(unwrapExpression(member.property));
  if (literal !== null) return literal;
  const resolved = resolveName(member.property);
  return typeof resolved === "string" ? resolved : null;
}

function staticPropKey(prop, resolveName) {
  if (prop.type !== "Property") return null;
  if (!prop.computed) return propertyName(prop.key);
  const literal = literalString(unwrapExpression(prop.key));
  if (literal !== null) return literal;
  const resolved = resolveName(prop.key);
  return typeof resolved === "string" ? resolved : null;
}

function isGlobalObjectRoot(node, context) {
  const current = unwrapExpression(node);
  if (current?.type === "Identifier") {
    return current.name === "Object" && !hasLocalBinding(current, context);
  }
  if (current?.type !== "MemberExpression") return false;
  const root = unwrapExpression(current.object);
  if (
    root?.type !== "Identifier" ||
    !GLOBAL_ROOTS.has(root.name) ||
    hasLocalBinding(root, context)
  ) {
    return false;
  }
  return !current.computed && current.property?.name === "Object";
}

function isObjectAssignCallee(node, context, resolveName, assignAliases) {
  const current = unwrapSequence(node);
  if (!current) return false;
  if (current.type === "Identifier") {
    const variable = findVariable(context.sourceCode, current);
    return Boolean(variable && assignAliases.has(variable));
  }
  if (current.type !== "MemberExpression") return false;
  if (memberKey(current, resolveName) !== "assign") return false;
  return isGlobalObjectRoot(current.object, context);
}

function collectObjectAssignAliases(program, context, resolveName) {
  const aliases = new Set();
  function walk(node) {
    if (!node?.type) return;
    if (node.type === "VariableDeclarator" && node.init) {
      if (node.id.type === "Identifier") {
        const init = unwrapSequence(node.init);
        if (isObjectAssignCallee(init, context, resolveName, aliases)) {
          const variable = findVariable(context.sourceCode, node.id);
          if (isImmutableConst(variable)) aliases.add(variable);
        }
      } else if (node.id.type === "ObjectPattern" && isGlobalObjectRoot(node.init, context)) {
        for (const prop of node.id.properties) {
          if (prop.type !== "Property" || prop.value.type !== "Identifier") continue;
          if (staticPropKey(prop, resolveName) !== "assign") continue;
          const variable = findVariable(context.sourceCode, prop.value);
          if (isImmutableConst(variable)) aliases.add(variable);
        }
      }
    }
    for (const key of context.sourceCode.visitorKeys[node.type] || []) {
      const value = node[key];
      if (Array.isArray(value)) {
        for (const child of value) walk(child);
      } else {
        walk(value);
      }
    }
  }
  walk(program);
  return aliases;
}

module.exports = {
  collectObjectAssignAliases,
  isObjectAssignCallee,
  staticPropKey,
};
