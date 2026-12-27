"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { matchesAny } = require("./async-patterns");
const { memberPropertyName, resolveVariable } = require("./async-target-bindings");
const { staticPropertyName } = require("./imported-call-options");

function staticMemberName(member) {
  if (member?.type !== "MemberExpression") return null;
  if (!member.computed && member.property?.type !== "Identifier") return null;
  return memberPropertyName(member);
}

function isDynamicReceiverRoot(node) {
  if (node?.type === "CallExpression" || node?.type === "ThisExpression") return true;
  if (node?.type === "LogicalExpression" || node?.type === "ConditionalExpression") return true;
  if (node?.type === "MemberExpression") return node.computed;
  if (node?.type === "AwaitExpression") {
    return unwrapExpression(node.argument)?.type === "CallExpression";
  }
  return false;
}

function resolveReceiver(node) {
  const parts = [];
  let current = unwrapExpression(node);
  while (current?.type === "MemberExpression") {
    const name = staticMemberName(current);
    // An unknown key ends the proven suffix. Never skip over it to join segments.
    if (!name) break;
    parts.unshift(name);
    current = unwrapExpression(current.object);
  }
  if (current?.type === "Identifier") {
    const path = [current.name, ...parts];
    return { kind: "static", path, source: path.join(".") };
  }
  if (parts.length === 0 || !isDynamicReceiverRoot(current)) return null;
  const source = current.type === "ThisExpression" ? `this.${parts.join(".")}` : parts.join(".");
  return { kind: "dynamic", suffix: parts, source };
}

function hasWriteAfterInit(variable) {
  const defNames = new Set(variable.defs.map((def) => def.name));
  // Parameter defaults can look like non-init writes on the declaration identifier.
  return variable.references.some(
    (ref) => ref.isWrite() && !ref.init && !defNames.has(ref.identifier),
  );
}

function patternPropertyName(identifier) {
  const parent = identifier?.parent;
  if (parent?.type !== "Property" || parent.value !== identifier) return null;
  return staticPropertyName(parent);
}

function isParameterDerived(node, context, seen = new Set()) {
  let current = unwrapExpression(node);
  while (current?.type === "MemberExpression") {
    if (!staticMemberName(current)) return false;
    current = unwrapExpression(current.object);
  }
  if (current?.type !== "Identifier") return false;
  const variable = resolveVariable(current, context);
  if (
    !variable ||
    seen.has(variable) ||
    variable.defs.length !== 1 ||
    hasWriteAfterInit(variable)
  ) {
    return false;
  }
  const def = variable.defs[0];
  if (def.type === "Parameter") return true;
  if (
    def.type !== "Variable" ||
    !def.node?.init ||
    def.name?.parent?.type === "AssignmentPattern"
  ) {
    return false;
  }
  seen.add(variable);
  return isParameterDerived(def.node.init, context, seen);
}

function localNamesFor(identifier, defName) {
  const propName = patternPropertyName(defName);
  return propName && propName !== identifier.name ? [identifier.name, propName] : [identifier.name];
}

function resolveLocalCalleeNames(callee, context) {
  if (callee?.type !== "Identifier") return null;
  const variable = resolveVariable(callee, context);
  if (!variable || variable.defs.length !== 1 || hasWriteAfterInit(variable)) return null;
  const def = variable.defs[0];
  if (def.type === "Parameter") return localNamesFor(callee, def.name);
  if (
    def.type === "Variable" &&
    def.node?.init &&
    (def.node.id.type === "ObjectPattern" || def.node.id.type === "ArrayPattern") &&
    isParameterDerived(def.node.init, context, new Set([variable]))
  ) {
    return localNamesFor(callee, def.name);
  }
  return null;
}

// Spelling only: the binding, if any, is never consulted.
function identifierMatches(node, targets) {
  const callee = unwrapSequence(node.callee);
  if (callee?.type !== "Identifier") return [];
  return targets
    .filter((target) => matchesAny(callee.name, target.identifierNamePatterns))
    .map((target) => ({
      target,
      resolved: { source: "identifier", calleeName: callee.name },
      arguments: node.arguments,
    }));
}

module.exports = {
  identifierMatches,
  resolveLocalCalleeNames,
  resolveReceiver,
  staticMemberName,
};
