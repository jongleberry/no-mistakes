"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName, resolveVariable } = require("./async-target-bindings");
const { literalString, propertyName } = require("./logical-call");
const { isUnshadowedGlobal } = require("./test-no-fixed-temp-paths-bindings");

const PATTERN_WRAPPERS = new Set([
  "ArrayPattern",
  "AssignmentPattern",
  "ObjectPattern",
  "Property",
  "RestElement",
]);

function assignedExpression(identifier) {
  let node = identifier;
  while (PATTERN_WRAPPERS.has(node.parent?.type)) node = node.parent;
  if (node.parent?.type === "AssignmentExpression" && node.parent.left === node)
    return node.parent.right;
  return node.parent?.type === "VariableDeclarator" ? node.parent.init : null;
}

function keyOf(property) {
  return property.computed ? literalString(property.key) : propertyName(property.key);
}

function recordPrototypeWrite(target, context, writes) {
  const member = unwrapExpression(target);
  if (member?.type !== "MemberExpression") return;
  const prototype = unwrapExpression(member.object);
  if (
    memberPropertyName(prototype) !== "prototype" ||
    !isUnshadowedGlobal(unwrapExpression(prototype.object), "Object", context)
  )
    return;
  const name = memberPropertyName(member);
  if (!writes.has(name)) writes.set(name, member.range[0]);
}

function preservesSelfDefault(pattern, context, prototypeWrites) {
  if (pattern?.type !== "AssignmentPattern" || pattern.left?.type !== "Identifier") return false;
  const fallback = unwrapExpression(pattern.right);
  if (fallback?.type !== "Identifier") return false;
  const variable = resolveVariable(pattern.left, context);
  if (!variable || resolveVariable(fallback, context) !== variable) return false;
  const property = pattern.parent;
  const object = property?.parent;
  if (property?.type !== "Property" || object?.type !== "ObjectPattern") return false;
  if (object.properties[0] !== property) return false;
  const assignment = object.parent;
  if (assignment?.type !== "AssignmentExpression" || assignment.left !== object) return false;
  const source = unwrapExpression(assignment.right);
  if (source?.type !== "ObjectExpression") return false;
  const key = keyOf(property);
  if (key === null || key in Object.prototype) return false;
  const previousWrite = Math.min(
    prototypeWrites.get(key) ?? Infinity,
    prototypeWrites.get(null) ?? Infinity,
  );
  if (previousWrite < assignment.range[0]) return false;
  return source.properties.every((entry) => {
    if (
      entry.type !== "Property" ||
      entry.kind !== "init" ||
      unwrapExpression(entry.value)?.type !== "Literal"
    )
      return false;
    const sourceKey = keyOf(entry);
    return sourceKey !== null && sourceKey !== key && sourceKey !== "__proto__";
  });
}

module.exports = { assignedExpression, preservesSelfDefault, recordPrototypeWrite };
