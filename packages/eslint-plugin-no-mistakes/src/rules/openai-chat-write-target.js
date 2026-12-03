"use strict";

const { unwrapExpression, unwrapSequence, unwrapTransparentParent } = require("./async-ast");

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
    if (
      parent.type === "UpdateExpression" ||
      (parent.type === "UnaryExpression" && parent.operator === "delete")
    ) {
      return true;
    }
    if (
      (parent.type === "ForOfStatement" || parent.type === "ForInStatement") &&
      unwrapTransparentParent(parent.left) === current
    ) {
      if (parent.type === "ForInStatement") {
        const source = unwrapSequence(unwrapExpression(parent.right));
        if (source.type === "ObjectExpression" && source.properties.length === 0) return false;
      }
      return true;
    }
    if (parent.type === "MemberExpression" && unwrapTransparentParent(parent.object) === current) {
      current = parent;
      continue;
    }
    if (
      parent.type === "Property" &&
      parent.parent.type === "ObjectPattern" &&
      unwrapTransparentParent(parent.value) === current
    ) {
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

module.exports = { isAssigned };
