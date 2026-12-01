"use strict";

const { unwrapExpression, unwrapSequence, unwrapTransparentParent } = require("./async-ast");
const { literalString } = require("./ast-property-name");
const { constString } = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function propertyName(member, context) {
  if (!member.computed) return member.property.name;
  return literalString(unwrap(member.property)) ?? constString(member.property, context);
}

function isAssigned(node) {
  let current = unwrapTransparentParent(node);
  while (current?.parent) {
    const parent = current.parent;
    if (
      parent.type === "AssignmentExpression" &&
      unwrapTransparentParent(parent.left) === current
    ) {
      return true;
    }
    if (parent.type === "ForOfStatement" && unwrapTransparentParent(parent.left) === current) {
      return true;
    }
    if (parent.type === "MemberExpression" && unwrapTransparentParent(parent.object) === current) {
      current = parent;
      continue;
    }
    if (parent.type === "Property" && unwrapTransparentParent(parent.value) === current) {
      current = parent.parent;
      continue;
    }
    if (parent.type === "AssignmentPattern" && unwrapTransparentParent(parent.left) === current) {
      current = parent;
      continue;
    }
    if (parent.type === "ArrayPattern" || parent.type === "RestElement") {
      current = parent.type === "ArrayPattern" ? parent : parent.parent;
      continue;
    }
    return false;
  }
}

// A write to this name, or to a property under it, means the initializer is stale.
function writtenPath(identifier, context) {
  const names = [];
  let current = unwrapTransparentParent(identifier);
  while (
    current.parent?.type === "MemberExpression" &&
    unwrapTransparentParent(current.parent.object) === current
  ) {
    const name = propertyName(current.parent, context);
    if (name == null) return isAssigned(current.parent) ? names : null;
    names.push(name);
    current = unwrapTransparentParent(current.parent);
  }
  return isAssigned(current) ? names : null;
}

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (write[index] !== path[index]) return false;
  }
  return true;
}

function propertyBlocked(variable, path, context) {
  if (!variable) return false;
  return variable.references.some((reference) => {
    const written = writtenPath(reference.identifier, context);
    return written != null && blocksProperty(written, path);
  });
}

module.exports = { propertyBlocked };
