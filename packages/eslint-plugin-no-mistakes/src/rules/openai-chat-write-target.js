"use strict";

const { resolveVariable } = require("./async-target-bindings");
const { propertyName } = require("./ast-property-name");
const { arrayContainer, arrayIndex } = require("./openai-chat-array");
const { MAX_DEPTH, computedName } = require("./openai-chat-path");

const { unwrapExpression, unwrapSequence, unwrapTransparentParent } = require("./async-ast");
const indicesByArray = new WeakMap();

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (path[index] != null && write[index] != null && write[index] !== path[index]) return false;
  }
  return true;
}

function blocksGrowth(write, minIndex, base) {
  if (minIndex == null || !base || !blocksProperty(write, base)) return false;
  const slot = write[base.length];
  return arrayIndex(slot) && Number(slot) >= minIndex;
}

function isNestedRowPath(path, base) {
  return path.slice(base.length).every((key) => key === null || arrayIndex(key));
}

function mutationMatches(receiver, base, includeNestedRows) {
  return (
    blocksProperty(receiver, base) &&
    (receiver.length === base.length ||
      (includeNestedRows && receiver.length > base.length && isNestedRowPath(receiver, base)))
  );
}

function aliasArrayBase(base, prefix, includeNestedRows) {
  if (!base || !blocksProperty(prefix, base)) return null;
  return prefix.length <= base.length || (includeNestedRows && isNestedRowPath(prefix, base))
    ? base.slice(prefix.length)
    : null;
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

function arrayHolder(value, context) {
  const array = value.parent;
  const declaration = array?.parent;
  if (
    array?.type !== "ArrayExpression" ||
    declaration?.type !== "VariableDeclarator" ||
    declaration.init !== array ||
    declaration.id.type !== "Identifier"
  )
    return null;
  let indices = indicesByArray.get(array);
  if (!indices) {
    indices = new Map();
    for (const [index, element] of array.elements.entries()) {
      if (element?.type === "SpreadElement") break;
      if (element) indices.set(element, String(index));
    }
    indicesByArray.set(array, indices);
  }
  const key = indices.get(value);
  if (key === undefined) return null;
  const variable = resolveVariable(declaration.id, context);
  return variable ? { variable, key } : null;
}

function collectAliases(target, prefix, context, aliases, depth = 0, complete = true) {
  if (target?.type === "Identifier") {
    const variable = resolveVariable(target, context);
    if (variable) aliases.push({ variable, prefix, complete });
    return;
  }
  if (target?.type !== "ObjectPattern" && target?.type !== "ArrayPattern") return;
  if (depth >= MAX_DEPTH) {
    aliases.push({ prefix, complete: false });
    return;
  }
  if (target?.type === "ArrayPattern") {
    for (const [index, element] of target.elements.entries()) {
      const value = element?.type === "AssignmentPattern" ? element.left : element;
      collectAliases(value, complete ? prefix.concat(String(index)) : prefix, context, aliases, depth + 1, complete);
    }
    return;
  }
  for (const prop of target.properties) {
    if (prop.type !== "Property") continue;
    const name = prop.computed ? computedName(prop.key, context) : propertyName(prop.key);
    const known = complete && name != null;
    const value = prop.value.type === "AssignmentPattern" ? prop.value.left : prop.value;
    collectAliases(value, known ? prefix.concat(name) : prefix, context, aliases, depth + 1, known);
  }
}

function valueParent(node) {
  let current = unwrapTransparentParent(node);
  while (
    current.parent?.type === "SequenceExpression" &&
    current.parent.expressions.at(-1) === current
  ) {
    current = unwrapTransparentParent(current.parent);
  }
  return current;
}

function aliasValueParent(node, context) {
  if (node.parent?.type !== "AwaitExpression" || !arrayContainer(node.parent, context)) return node;
  for (let depth = 0; depth < MAX_DEPTH && node.parent?.type === "AwaitExpression"; depth += 1) {
    node = valueParent(node.parent);
  }
  return node;
}

module.exports = {
  aliasArrayBase,
  aliasValueParent,
  arrayHolder,
  blocksGrowth,
  blocksProperty,
  collectAliases,
  isAssigned,
  mutationMatches,
  valueParent,
};
