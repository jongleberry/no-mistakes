"use strict";

const { unwrapExpression, unwrapSequence, unwrapTransparentParent } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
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

function memberChain(identifier, context) {
  const names = [];
  let current = unwrapTransparentParent(identifier);
  while (
    current.parent?.type === "MemberExpression" &&
    unwrapTransparentParent(current.parent.object) === current
  ) {
    const name = propertyName(current.parent, context);
    if (name == null) return { node: current.parent, names, complete: false };
    names.push(name);
    current = unwrapTransparentParent(current.parent);
  }
  return { node: current, names, complete: true };
}

// A write to this name, or to a property under it, means the initializer is stale.
function writtenPath(identifier, context) {
  const chain = memberChain(identifier, context);
  return isAssigned(chain.node) ? chain.names : null;
}

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (write[index] !== path[index]) return false;
  }
  return true;
}

function aliasReference(reference, context) {
  const chain = memberChain(reference.identifier, context);
  if (!chain.complete) return null;
  const parent = chain.node.parent;
  let target = null;
  if (
    parent?.type === "VariableDeclarator" &&
    parent.id?.type === "Identifier" &&
    unwrap(parent.init) === chain.node
  ) {
    target = parent.id;
  } else if (
    parent?.type === "AssignmentExpression" &&
    parent.operator === "=" &&
    parent.left?.type === "Identifier" &&
    unwrap(parent.right) === chain.node
  ) {
    target = parent.left;
  }
  const variable = target ? resolveVariable(target, context) : null;
  return variable ? { variable, prefix: chain.names } : null;
}

function propertyBlocked(variable, path, context, seen = new Set(), isAlias = false) {
  if (!variable || seen.has(variable)) return false;
  const next = new Set(seen).add(variable);
  return variable.references.some((reference) => {
    const written = writtenPath(reference.identifier, context);
    if (written != null && (!isAlias || written.length > 0) && blocksProperty(written, path)) {
      return true;
    }
    const alias = aliasReference(reference, context);
    return alias && blocksProperty(alias.prefix, path)
      ? propertyBlocked(alias.variable, path.slice(alias.prefix.length), context, next, true)
      : false;
  });
}

module.exports = { propertyBlocked };
