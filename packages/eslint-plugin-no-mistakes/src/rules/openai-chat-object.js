"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const { classStaticMember } = require("./openai-chat-class");
const { propertyBlocked } = require("./openai-chat-writes");
const { OTHER, SDK, UNKNOWN, sdk, other, unknown, pathOf } = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function objectExpression(node, context, seen, variables = [], base = []) {
  node = unwrap(node);
  if (!node) return null;
  if (node.type === "ObjectExpression") return { object: node, variables, base };
  if (seen.has(node) || node.type !== "Identifier") return null;
  const resolved = resolveVariable(node, context);
  if (!resolved || resolved.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = resolved.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  const next = new Set(seen);
  next.add(node);
  return objectExpression(def.node.init, context, next, variables.concat(resolved), []);
}

function isProtoProperty(prop) {
  if (prop.computed || prop.method || prop.kind !== "init") return false;
  if (prop.key.type === "Identifier") return prop.key.name === "__proto__";
  return prop.key.type === "Literal" && prop.key.value === "__proto__";
}

function staticKey(prop) {
  if (prop.computed) {
    const literal = literalString(unwrap(prop.key));
    return literal == null ? undefined : literal;
  }
  if (prop.key.type === "Identifier") return prop.key.name;
  if (
    prop.key.type === "Literal" &&
    (typeof prop.key.value === "string" || typeof prop.key.value === "number")
  ) {
    return String(prop.key.value);
  }
  return undefined;
}

function arrowObject(node, context, seen) {
  node = unwrap(node);
  if (node?.type !== "CallExpression") return null;
  const callee = unwrap(node.callee);
  if (callee?.type !== "ArrowFunctionExpression") return null;
  return objectExpression(callee.body, context, seen);
}

function spreadIsPrimitive(node, context, seen) {
  node = unwrap(node);
  if (!node) return false;
  if (seen.has(node)) return false;
  if (node.type === "Literal") return node.value === null || typeof node.value !== "object";
  if (node.type !== "Identifier") return false;
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  if (isReassigned(node, context)) return false;
  const def = variable.defs[0];
  if (def?.type !== "Variable") return false;
  return spreadIsPrimitive(def.node.init, context, new Set(seen).add(node));
}

// A later data property wins. A getter, a setter, a write, or an unseen spread does not.
function lookup(found, name, context, seen) {
  const objectNode = found.object;
  const path = found.base.concat(name);
  if (found.variables.some((variable) => propertyBlocked(variable, path, context))) {
    return undefined;
  }
  let value = null;
  let blocked = false;
  let proto = null;
  const next = new Set(seen);
  next.add(objectNode);
  for (const prop of objectNode.properties) {
    if (prop.type === "SpreadElement") {
      const inner =
        objectExpression(prop.argument, context, next) || arrowObject(prop.argument, context, next);
      if (inner) {
        if (next.has(inner.object)) blocked = true;
        else {
          const nested = lookup(inner, name, context, next);
          if (nested === undefined) blocked = true;
          else if (nested) {
            value = nested;
            blocked = false;
          }
        }
        continue;
      }
      if (!spreadIsPrimitive(prop.argument, context, next)) blocked = true;
      continue;
    }
    if (isProtoProperty(prop)) {
      proto = prop.value;
      continue;
    }
    const key = staticKey(prop);
    if (key === undefined) {
      blocked = true;
      continue;
    }
    if (key === name) {
      if (prop.kind === "get") {
        value = null;
        blocked = true;
      } else if (prop.kind !== "set") {
        value = prop.value;
        blocked = false;
      }
    }
  }
  if (blocked) return undefined;
  if (value) return value;
  if (!proto) return null;
  const protoNode = unwrap(proto);
  if (protoNode?.type === "Literal" && protoNode.value === null) return null;
  const innerProto = objectExpression(proto, context, next) || arrowObject(proto, context, next);
  if (!innerProto || next.has(innerProto.object)) return undefined;
  return lookup(innerProto, name, context, next);
}

function unresolved(segments) {
  return { status: UNKNOWN, segments };
}

function read(node, segments, index, tools, seen, binding) {
  const { context, modules, classify, leaf } = tools;
  // The last property's value is the receiver. An object keeps walking.
  if (index >= segments.length) {
    const origin = leaf(node, context, modules, seen);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  const found =
    node.type === "ObjectExpression"
      ? { object: node, variables: binding?.variables ?? [], base: binding?.base ?? [] }
      : objectExpression(node, context, seen);
  if (!found) {
    if (seen.has(node)) return unresolved(segments);
    const nested = classStaticPath(node, segments.slice(index), tools, seen);
    if (nested) return nested.status === UNKNOWN ? unresolved(segments) : nested;
    const origin = classify(node, context, modules, seen);
    const rest = segments.slice(index);
    if (origin.status === SDK) return sdk(origin.segments.concat(rest));
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (seen.has(found.object)) return unresolved(segments);
  const next = new Set(seen);
  next.add(found.object);
  const segment = segments[index];
  if (segment == null) return unresolved(segments);
  const value = lookup(found, segment, context, next);
  if (value === undefined) return unresolved(segments);
  if (value === null) return other();
  return read(unwrap(value), segments, index + 1, tools, next, {
    variables: found.variables,
    base: found.base.concat(segment),
  });
}

function classStaticPath(root, segments, tools, seen) {
  const found = classStaticMember(
    root,
    segments[0],
    tools.context,
    tools.modules,
    seen,
    tools.classify,
  );
  if (!found) return null;
  if (found.state === "unknown") return unresolved(segments);
  if (found.state !== "value") return other();
  return read(unwrap(found.node), segments, 1, tools, new Set(seen).add(root), null);
}

function objectPath(root, segments, context, modules, seen, classify, leaf = classify) {
  const tools = { context, modules, classify, leaf };
  const found = objectExpression(root, context, seen);
  if (found) return read(found.object, segments, 0, tools, seen, found);
  return classStaticPath(root, segments, tools, seen);
}

function memberOrigin(node, context, modules, seen, classify) {
  const peeled = pathOf(node, context, false);
  const origin = classify(peeled.root, context, modules, seen);
  if (origin.status === SDK) return sdk(origin.segments.concat(peeled.segments));
  if (origin.status === OTHER && peeled.segments.length > 0) {
    const member = objectPath(peeled.root, peeled.segments, context, modules, seen, classify);
    if (member?.status === SDK) return sdk(member.segments);
    if (member?.status === UNKNOWN) return unknown();
    if (member) return other();
  }
  return origin;
}

module.exports = { lookup, memberOrigin, objectExpression, objectPath, spreadIsPrimitive };
