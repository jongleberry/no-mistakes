"use strict";

const { unwrapExpression, unwrapSequence, unwrapTransparentParent } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const {
  OTHER,
  SDK,
  UNKNOWN,
  constString,
  sdk,
  other,
  unknown,
  pathOf,
} = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function propertyName(member, context) {
  if (!member.computed) return member.property.name;
  return literalString(unwrap(member.property)) ?? constString(member.property, context);
}

function isAssigned(node) {
  const current = unwrapTransparentParent(node);
  const parent = current.parent;
  if (parent?.type === "AssignmentExpression" && parent.left === current) return true;
  if (parent?.type === "MemberExpression" && unwrapTransparentParent(parent.object) === current) {
    return isAssigned(parent);
  }
  return false;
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

function objectExpression(node, context, seen, variable = null, base = []) {
  node = unwrap(node);
  if (!node) return null;
  if (node.type === "ObjectExpression") return { object: node, variable, base };
  if (seen.has(node) || node.type !== "Identifier") return null;
  const resolved = resolveVariable(node, context);
  if (!resolved || resolved.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = resolved.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  const next = new Set(seen);
  next.add(node);
  return objectExpression(def.node.init, context, next, resolved, []);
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

// A later own property wins. A getter, a write, or a later unseen spread does not.
function lookup(found, name, context, modules, seen, classify) {
  const objectNode = found.object;
  const path = found.base.concat(name);
  if (propertyBlocked(found.variable, path, context)) return undefined;
  let value = null;
  let blocked = false;
  const next = new Set(seen);
  next.add(objectNode);
  for (const prop of objectNode.properties) {
    if (prop.type === "SpreadElement") {
      const inner = objectExpression(prop.argument, context, next);
      if (inner) {
        if (next.has(inner.object)) blocked = true;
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
      if (prop.kind === "get") {
        value = null;
        blocked = true;
      } else {
        value = prop.value;
        blocked = false;
      }
    }
  }
  if (blocked) return undefined;
  if (value) return value;
  return null;
}

function unresolved(segments) {
  return { status: UNKNOWN, segments };
}

function read(node, segments, index, context, modules, seen, classify, binding) {
  // The last property's value is the receiver. An object keeps walking.
  if (index >= segments.length) {
    const origin = classify(node, context, modules, seen);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  const found =
    node.type === "ObjectExpression"
      ? { object: node, variable: binding?.variable ?? null, base: binding?.base ?? [] }
      : objectExpression(node, context, seen);
  if (!found) {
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
  const value = lookup(found, segment, context, modules, next, classify);
  if (value === undefined) return unresolved(segments);
  if (value === null) return other();
  return read(unwrap(value), segments, index + 1, context, modules, next, classify, {
    variable: found.variable,
    base: found.base.concat(segment),
  });
}

function propertyValue(root, name, context, modules, classify) {
  if (!root || typeof name !== "string") return null;
  const found = objectExpression(root, context, new Set());
  if (!found) return null;
  const value = lookup(found, name, context, modules, new Set(), classify);
  if (value === undefined) return "unresolved";
  if (!value) return "missing";
  return value;
}

function tracedProperty(source, name, segments, status, tools) {
  const next = segments.concat(name);
  const property = propertyValue(source, name, tools.context, tools.modules, tools.classify);
  if (property === "missing") return null;
  if (property === "unresolved") return { segments: next, status: UNKNOWN, source: null };
  if (!property) return { segments: next, status, source: null };
  const combined = tools.combine(property, tools.context, tools.modules);
  return { segments: combined.segments, status: combined.status, source: property };
}

function objectPath(root, segments, context, modules, seen, classify) {
  const found = objectExpression(root, context, seen);
  if (!found) return null;
  return read(found.object, segments, 0, context, modules, seen, classify, found);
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

module.exports = { memberOrigin, objectPath, tracedProperty };
