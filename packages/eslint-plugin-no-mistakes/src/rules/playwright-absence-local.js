"use strict";

const { isFunction, unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");

function hasPropertyWrite(variable) {
  return variable.references.some((ref) => {
    const id = unwrapTransparentParent(ref.identifier);
    const member = id.parent;
    if (member?.type !== "MemberExpression" || member.object !== id) return false;
    const target = unwrapTransparentParent(member);
    const parent = target.parent;
    return (
      (parent?.type === "AssignmentExpression" && parent.left === target) ||
      (parent?.type === "UnaryExpression" && parent.operator === "delete") ||
      parent?.type === "UpdateExpression"
    );
  });
}

function resolveLocalObject(node, context, seen) {
  const target = unwrapExpression(node);
  if (target.type === "ObjectExpression") return target;
  if (target.type !== "Identifier") return null;
  const variable = resolveVariable(target, context);
  if (
    !variable ||
    seen.has(variable) ||
    variable.defs.length !== 1 ||
    isReassigned(target, context) ||
    hasPropertyWrite(variable)
  ) {
    return null;
  }
  const [def] = variable.defs;
  if (def.type !== "Variable" || def.node.id.type !== "Identifier" || !def.node.init) return null;
  const next = new Set(seen);
  next.add(variable);
  return resolveLocalObject(def.node.init, context, next);
}

function resolveLocalFunction(node, context, memberKey, propertyKey, seen = new Set()) {
  const target = unwrapExpression(node);
  if (target.type === "MemberExpression") {
    const key = memberKey(target);
    const object = key ? resolveLocalObject(target.object, context, seen) : null;
    if (!object) return null;
    for (let index = object.properties.length - 1; index >= 0; index -= 1) {
      const property = object.properties[index];
      if (property.type === "SpreadElement") return null;
      if (propertyKey(property) === key) {
        if (seen.has(property)) return null;
        const next = new Set(seen);
        next.add(property);
        const value = unwrapExpression(property.value);
        return isFunction(value)
          ? value
          : resolveLocalFunction(value, context, memberKey, propertyKey, next);
      }
    }
    return null;
  }
  if (target.type !== "Identifier") return null;
  const variable = resolveVariable(target, context);
  if (!variable || seen.has(variable) || variable.defs.length !== 1) return null;
  const [def] = variable.defs;
  if (def.type === "FunctionName") {
    return variable.references.some((ref) => ref.isWrite() && !ref.init) || !isFunction(def.node)
      ? null
      : def.node;
  }
  if (
    def.type === "Variable" &&
    def.node.id.type === "Identifier" &&
    def.node.init &&
    !isReassigned(target, context)
  ) {
    const init = unwrapExpression(def.node.init);
    if (isFunction(init)) return init;
    const next = new Set(seen);
    next.add(variable);
    return resolveLocalFunction(init, context, memberKey, propertyKey, next);
  }
  return null;
}

const INVOKED_CALLBACK_METHODS = new Set([
  "map",
  "forEach",
  "flatMap",
  "filter",
  "some",
  "every",
  "find",
  "findIndex",
  "findLast",
  "findLastIndex",
  "reduce",
  "reduceRight",
  "then",
  "catch",
  "finally",
]);

function invokedCallbackArgs(callNode, memberKey) {
  const callee = unwrapExpression(callNode.callee);
  if (callee.type !== "MemberExpression") return [];
  const key = memberKey(callee);
  if (!key || !INVOKED_CALLBACK_METHODS.has(key)) return [];
  return key === "then" ? callNode.arguments.slice(0, 2) : callNode.arguments.slice(0, 1);
}

module.exports = { invokedCallbackArgs, resolveLocalFunction };
