"use strict";

const { isTransparentExpression, unwrapExpression } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { rootIdentifier } = require("./import-member");
const {
  isMutableInitializer,
  memberKey,
  mutationSegments,
} = require("./test-no-shared-state-helpers");
const { propertyName } = require("./test-no-shared-state-callees");

const NEW_VALUES = new Set([
  "ArrowFunctionExpression",
  "BinaryExpression",
  "ClassExpression",
  "FunctionExpression",
  "Literal",
  "NewExpression",
  "TemplateLiteral",
  "UnaryExpression",
]);
// These return a new array that still holds the source's elements.
const COPYING_METHODS = new Set(
  "concat filter flat flatMap map slice toReversed toSorted toSpliced with".split(" "),
);
const RETURNS_ARGUMENT = new Set(["assign", "freeze", "seal"]);
// These move the values of their argument to other keys.
const MOVES_KEYS = new Set(["entries", "fromEntries", "groupBy", "values"]);

function contains(outer, inner) {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

function overlaps(prefix, path) {
  return (
    prefix.length <= path.length &&
    prefix.every((key, index) => key === null || path[index] === null || key === path[index])
  );
}

function freshObject(value, [key, ...rest], again) {
  if (key === undefined) return true;
  // What a getter returns is unknown.
  const freshProperty = (property) => property.kind === "init" && again(property.value, rest);
  for (const property of value.properties.toReversed()) {
    if (property.type === "SpreadElement") {
      if (!again(property.argument, [key, ...rest])) return false;
      continue;
    }
    const name = property.computed ? null : propertyName(property.key);
    if (name !== null && name === key) return freshProperty(property);
    if ((name === null || key === null) && !freshProperty(property)) return false;
  }
  return true;
}

function freshArray(value, path, again) {
  if (path.length === 0) return true;
  return value.elements.every(
    (element) =>
      !element ||
      (element.type === "SpreadElement"
        ? again(element.argument, path)
        : again(element, path.slice(1))),
  );
}

function chainRoot(node) {
  const root = rootIdentifier(node);
  if (root) return root;
  let current = unwrapExpression(node);
  while (current.type === "MemberExpression") current = unwrapExpression(current.object);
  return current.type === "CallExpression" ? chainRoot(current.callee) : null;
}

// A factory result counts as new. A lookup in this file's own collection does
// not, and Object and Array helpers keep the objects they are given.
function freshCall(value, path, context, again) {
  const callee = unwrapExpression(value.callee);
  if (callee.type === "Identifier") return callee.name !== "require";
  if (callee.type !== "MemberExpression") return callee.type === "CallExpression";
  const root = chainRoot(callee);
  const def = root && resolveVariable(root, context)?.defs[0];
  const method = memberKey(callee);
  if (!def && (root?.name === "Object" || root?.name === "Array")) {
    const kept = RETURNS_ARGUMENT.has(method) ? 1 : 0;
    const sources = path.length === 0 ? value.arguments.slice(0, kept) : value.arguments;
    const from = MOVES_KEYS.has(method) ? [null, ...path.map(() => null)] : path;
    return sources.every((argument) => again(argument, from));
  }
  if (def?.type !== "Variable" || !isMutableInitializer(def.node.init)) return true;
  return path.length === 0 && COPYING_METHODS.has(method);
}

// Does every `local.key = value` in the file put a new object at `path`?
function freshWrites(variable, path, again) {
  return variable.references.every(({ identifier }) => {
    let target = identifier;
    while (target.parent.object === target || isTransparentExpression(target.parent))
      target = target.parent;
    const write = target.parent;
    if (target === identifier || write.type !== "AssignmentExpression" || write.left !== target)
      return true;
    const at = mutationSegments(target);
    return !overlaps(at, path) || again(write.right, path.slice(at.length));
  });
}

function freshIdentifier(node, path, state, again) {
  if (node.name === "undefined") return true;
  const { context, hook, seen } = state;
  const variable = resolveVariable(node, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (!def || !hook || seen.has(variable) || !contains(hook, def.name)) return false;
  const visited = new Set(seen).add(variable);
  if (!freshWrites(variable, path, (value, rest) => again(value, rest, visited))) return false;
  // The runner passes each hook call its own arguments.
  if (def.type === "Parameter") return true;
  if (def.type !== "Variable" || isReassigned(node, context)) return false;
  const from = def.node.id.type === "Identifier" ? [] : [null];
  return again(def.node.init, [...from, ...path], visited);
}

// Is the object at `path` inside `node` made by this hook call? A null key is a
// key this file cannot read, so every property has to be new.
function isFresh(node, path, { context, hook, seen = new Set() }) {
  const value = unwrapExpression(node);
  const again = (next, rest = path, visited = seen) =>
    isFresh(next, rest, { context, hook, seen: visited });
  if (!value) return false;
  if (NEW_VALUES.has(value.type)) return true;
  switch (value.type) {
    case "AwaitExpression":
      return again(value.argument);
    case "AssignmentExpression":
      return value.operator === "=" && again(value.right);
    case "ConditionalExpression":
      return again(value.consequent) && again(value.alternate);
    case "LogicalExpression":
      return again(value.left) && again(value.right);
    case "MemberExpression":
      return again(value.object, [memberKey(value), ...path]);
    case "ArrayExpression":
      return freshArray(value, path, again);
    case "ObjectExpression":
      return freshObject(value, path, again);
    case "CallExpression":
      return freshCall(value, path, context, again);
    case "Identifier":
      return freshIdentifier(value, path, { context, hook, seen }, again);
    default:
      return false;
  }
}

module.exports = { contains, isFresh, overlaps };
