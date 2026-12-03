"use strict";

const {
  isFunction,
  unwrapExpression,
  unwrapSequence,
  unwrapTransparentParent,
} = require("./async-ast");
const { propertyName } = require("./ast-property-name");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { ARRAY_METHODS } = require("./no-object-mutation-ast");
const { MAX_DEPTH, constString, segmentName } = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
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
    const name = segmentName(current.parent, context);
    if (name == null) return { node: current.parent, names, complete: false };
    names.push(name);
    current = unwrapTransparentParent(current.parent);
  }
  return { node: current, names, complete: true };
}

// A write to this name, or to a property under it, means the initializer is stale.
function writtenPath(identifier, context, array) {
  const chain = memberChain(identifier, context);
  if (isAssigned(chain.node))
    return { path: chain.names, rebinding: chain.complete && chain.names.length === 0 };
  const parent = chain.node.parent;
  if (
    array &&
    chain.complete &&
    chain.names.length === 1 &&
    parent?.type === "CallExpression" &&
    parent.callee === chain.node &&
    ARRAY_METHODS.has(chain.names[0])
  )
    return { path: [], rebinding: false };
  return null;
}

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (path[index] != null && write[index] !== path[index]) return false;
  }
  return true;
}

function someAlias(target, context, path, prefix, visit, depth = 0, complete = true) {
  if (!blocksProperty(prefix, path)) return false;
  if (target?.type === "Identifier") {
    const variable = resolveVariable(target, context);
    return variable ? visit(variable, prefix, complete) : false;
  }
  if (target?.type !== "ObjectPattern") return false;
  if (depth >= MAX_DEPTH) return true;
  return target.properties.some((property) => {
    if (property.type !== "Property") return false;
    const key = unwrap(property.key);
    const name =
      property.computed && key?.type === "Identifier"
        ? constString(key, context)
        : propertyName(key);
    const known = complete && name != null;
    const value =
      property.value.type === "AssignmentPattern" ? property.value.left : property.value;
    const nextPrefix = known ? prefix.concat(name) : prefix;
    return someAlias(value, context, path, nextPrefix, visit, depth + 1, known);
  });
}

function someAliasReference(reference, context, path, visit) {
  const chain = memberChain(reference.identifier, context);
  if (!chain.complete) return false;
  let value = chain.node;
  while (value.parent?.type === "SequenceExpression" && value.parent.expressions.at(-1) === value) {
    value = unwrapTransparentParent(value.parent);
  }
  const parent = value.parent;
  let target = null;
  if (parent?.type === "VariableDeclarator" && parent.init === value) {
    target = parent.id;
  } else if (
    parent?.type === "AssignmentExpression" &&
    parent.operator === "=" &&
    parent.right === value
  ) {
    target = parent.left;
  }
  return someAlias(target, context, path, chain.names, visit);
}

function propertyBlocked(
  variable,
  path,
  context,
  seen = new Set(),
  isAlias = false,
  shallowOnly = false,
  budget = { remaining: 64 },
  isArrayAlias = false,
) {
  if (!variable || seen.has(variable)) return false;
  if (budget.remaining <= 0) return true;
  budget.remaining -= 1;
  const next = new Set(seen).add(variable);
  const array = isArrayAlias || unwrap(variable.defs[0]?.node.init)?.type === "ArrayExpression";
  return variable.references.some((reference) => {
    const written = writtenPath(reference.identifier, context, array);
    if (
      written &&
      (!isAlias || !written.rebinding) &&
      (!shallowOnly || written.path.length <= path.length) &&
      blocksProperty(written.path, path)
    ) {
      return true;
    }
    return someAliasReference(reference, context, path, (alias, prefix, complete) =>
      propertyBlocked(
        alias,
        complete ? path.slice(prefix.length) : [],
        context,
        next,
        true,
        shallowOnly && complete,
        budget,
        array && prefix.length === 0,
      ),
    );
  });
}

function hasLaterWrite(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function singleInit(node, context, variable = resolveVariable(node, context)) {
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  return def.node.init;
}

function localCallable(node, context, seen = new Set(), depth = 0) {
  node = unwrap(node);
  if (isFunction(node)) return { kind: "function", node, hops: depth };
  if (node.type === "ClassExpression") return { kind: "class", node, hops: depth };
  if (node.type !== "Identifier" || seen.has(node) || depth >= MAX_DEPTH) return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (
    (def.type === "FunctionName" || def.type === "ClassName" || isFunction(def.node)) &&
    hasLaterWrite(node, context)
  ) {
    return null;
  }
  if (def.type === "FunctionName") return { kind: "function", node: def.node, hops: depth };
  if (def.type === "ClassName") return { kind: "class", node: def.node, hops: depth };
  const initNode = singleInit(node, context, variable);
  if (!initNode) return null;
  const init = unwrap(initNode);
  if (isFunction(init)) return { kind: "function", node: init, hops: depth };
  if (init?.type === "ClassExpression") return { kind: "class", node: init, hops: depth };
  return init?.type === "Identifier"
    ? localCallable(init, context, new Set(seen).add(node), depth + 1)
    : null;
}

module.exports = { hasLaterWrite, localCallable, propertyBlocked, singleInit };
