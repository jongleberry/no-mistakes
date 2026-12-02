"use strict";

const { unwrapExpression, unwrapSequence, unwrapTransparentParent } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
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

// A write anywhere on the alias chain makes that static stale. A reassigned name stops the walk.
function bindingWritten(node, name, context, seen = new Set()) {
  node = unwrap(node);
  if (!node) return false;
  if (seen.has(node)) return false;
  if (node.type !== "Identifier") return false;
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  if (isReassigned(node, context)) return false;
  if (propertyBlocked(variable, [name], context)) return true;
  const def = variable.defs[0];
  if (def?.type !== "Variable") return false;
  if (def.node?.id?.type !== "Identifier") return false;
  const next = new Set(seen);
  next.add(node);
  return bindingWritten(def.node.init, name, context, next);
}

function walkStaticThis(node, path, context) {
  if (!node || typeof node !== "object") return false;
  if (
    node.type === "FunctionExpression" ||
    node.type === "FunctionDeclaration" ||
    node.type === "ClassDeclaration" ||
    node.type === "ClassExpression"
  ) {
    return false;
  }
  if (node.type === "ThisExpression") {
    const written = writtenPath(node, context);
    return written != null && blocksProperty(written, path);
  }
  for (const key of context.sourceCode.visitorKeys[node.type] || []) {
    const value = node[key];
    if (Array.isArray(value)) {
      if (value.some((child) => child?.type && walkStaticThis(child, path, context))) return true;
    } else if (value?.type && walkStaticThis(value, path, context)) {
      return true;
    }
  }
  return false;
}

// A write to `this.<name>` in a static field initializer makes that field stale.
function staticThisWritten(classNode, name, context) {
  return classNode.body.body.some(
    (member) =>
      member.type === "PropertyDefinition" &&
      member.static &&
      member.value &&
      walkStaticThis(member.value, [name], context),
  );
}

module.exports = { bindingWritten, propertyBlocked, staticThisWritten };
