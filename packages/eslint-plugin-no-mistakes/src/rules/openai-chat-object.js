"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const { OTHER, SDK, UNKNOWN, sdk, other, unknown, pathOf } = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function objectExpression(node, context, seen) {
  node = unwrap(node);
  if (!node) return null;
  if (node.type === "ObjectExpression") return node;
  if (seen.has(node) || node.type !== "Identifier") return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  const next = new Set(seen);
  next.add(node);
  return objectExpression(def.node.init, context, next);
}

function staticKey(prop) {
  if (prop.computed) {
    const literal = literalString(unwrap(prop.key));
    return literal == null ? undefined : literal;
  }
  if (prop.key.type === "Identifier") return prop.key.name;
  if (prop.key.type === "Literal" && typeof prop.key.value === "string") return prop.key.value;
  return undefined;
}

// Own properties win over an earlier spread. A spread this file cannot see
// blocks only when no later own property provides the name.
function lookup(objectNode, name, context, modules, seen, classify) {
  let value = null;
  let blocked = false;
  const next = new Set(seen);
  next.add(objectNode);
  for (const prop of objectNode.properties) {
    if (prop.type === "SpreadElement") {
      const inner = objectExpression(prop.argument, context, next);
      if (inner) {
        if (next.has(inner)) blocked = true;
        else {
          const nested = lookup(inner, name, context, modules, next, classify);
          if (nested === undefined) blocked = true;
          else if (nested) {
            value = nested;
            blocked = false;
          }
        }
        continue;
      }
      const origin = classify(prop.argument, context, modules, next);
      if (origin.status !== OTHER) blocked = true;
      continue;
    }
    const key = staticKey(prop);
    if (key === undefined) {
      blocked = true;
      continue;
    }
    if (key === name) {
      value = prop.value;
      blocked = false;
    }
  }
  if (value) return value;
  return blocked ? undefined : null;
}

function unresolved(segments) {
  return { status: UNKNOWN, segments };
}

function read(node, segments, index, context, modules, seen, classify) {
  // The last property's value is the receiver. An object keeps walking.
  if (index >= segments.length) {
    const origin = classify(node, context, modules, seen);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  const object = node.type === "ObjectExpression" ? node : objectExpression(node, context, seen);
  if (!object) {
    const origin = classify(node, context, modules, seen);
    const rest = segments.slice(index);
    if (origin.status === SDK) return sdk(origin.segments.concat(rest));
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (seen.has(object)) return unresolved(segments);
  const next = new Set(seen);
  next.add(object);
  const segment = segments[index];
  if (segment == null) return unresolved(segments);
  const value = lookup(object, segment, context, modules, next, classify);
  if (value === undefined) return unresolved(segments);
  if (value === null) return other();
  return read(unwrap(value), segments, index + 1, context, modules, next, classify);
}

function objectPath(root, segments, context, modules, seen, classify) {
  const object = objectExpression(root, context, seen);
  if (!object || segments.length === 0) return null;
  return read(object, segments, 0, context, modules, seen, classify);
}

function memberOrigin(node, context, modules, seen, classify) {
  const peeled = pathOf(node, context, false);
  const origin = classify(peeled.root, context, modules, seen);
  if (origin.status === SDK) return sdk(origin.segments.concat(peeled.segments));
  if (origin.status === OTHER && peeled.segments.length > 0) {
    const member = objectPath(peeled.root, peeled.segments, context, modules, seen, classify);
    if (member?.status === SDK) return sdk(member.segments);
    if (member?.status === UNKNOWN) return unknown();
    if (member?.status === OTHER) return other();
  }
  return origin;
}

module.exports = { memberOrigin, objectPath };
