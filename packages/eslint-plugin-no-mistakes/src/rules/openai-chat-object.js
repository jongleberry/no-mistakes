"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable, staticImportSource } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");
const { arrayIndex, arraySlot, stableVariable } = require("./openai-chat-array");
const { isExternalBinding } = require("./openai-chat-external-binding");
const { propertyBlocked, singleInit } = require("./openai-chat-writes");
const {
  MAX_DEPTH,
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

function literalContainer(node, context, seen, includeArray = false, variables = [], depth = 0) {
  node = unwrap(node);
  if (!node) return null;
  if (depth > MAX_DEPTH) return { hitDepth: true };
  if (node.type === "ObjectExpression" || (includeArray && node.type === "ArrayExpression")) {
    return { object: node, variables, base: [] };
  }
  if (seen.has(node) || node.type !== "Identifier") return null;
  const resolved = stableVariable(node, context);
  if (!resolved) return null;
  const next = new Set(seen).add(node);
  return literalContainer(
    resolved.defs[0].node.init,
    context,
    next,
    includeArray,
    variables.concat(resolved),
    depth + 1,
  );
}

function staticKey(prop, context) {
  const key = prop.computed ? unwrap(prop.key) : prop.key;
  if (!prop.computed && key.type === "Identifier") return key.name;
  if (
    key.type === "Literal" &&
    (typeof key.value === "string" ||
      typeof key.value === "number" ||
      typeof key.value === "boolean" ||
      typeof key.value === "bigint")
  ) {
    return String(key.value);
  }
  if (!prop.computed) return undefined;
  return (key.type === "Identifier" ? constString(key, context) : literalString(key)) ?? undefined;
}

// A later data property wins. A spread, `__proto__`, getter, write, or unknown key does not.
function lookup(found, name, context, path = found.base.concat(name)) {
  if (found.variables.some((variable) => propertyBlocked(variable, path, context)))
    return undefined;
  let value = null;
  let blocked = false;
  let getter = false;
  for (const prop of found.object.properties) {
    if (prop.type === "SpreadElement") {
      blocked = true;
      continue;
    }
    const key = staticKey(prop, context);
    if (key === undefined || (!prop.computed && !prop.method && key === "__proto__")) {
      blocked = true;
      getter ||= prop.kind === "get";
      continue;
    }
    if (key === name) {
      if (prop.kind === "get" || prop.kind === "set") {
        value = null;
        getter ||= prop.kind === "get";
        blocked = getter;
      } else {
        value = prop.value;
        blocked = false;
        getter = false;
      }
    }
  }
  return blocked ? undefined : (value ?? null);
}

function externalDestructureHops(node, def, context, modules, remaining) {
  const prop = def.name?.parent;
  if (prop?.type !== "Property" || prop.parent?.type !== "ObjectPattern" || prop.value !== def.name)
    return null;
  if (def.node?.id !== prop.parent || isReassigned(node, context)) return null;
  const name = staticKey(prop, context);
  let init = unwrap(def.node.init);
  for (let hops = 1; name != null && init?.type === "Identifier" && hops <= remaining; hops += 1) {
    const variable = resolveVariable(init, context);
    if (!variable || variable.defs.length !== 1 || propertyBlocked(variable, [name], context))
      return null;
    const source = staticImportSource(variable.defs[0]);
    if (source) return modules.has(source) ? null : hops;
    init = unwrap(singleInit(init, context, variable));
  }
  return null;
}

function unresolved(segments, hitDepth = false) {
  return { status: UNKNOWN, segments, hitDepth };
}

function read(node, segments, index, tools, seen, binding, depth = 0) {
  const { context, modules, classify, observeDepth } = tools;
  observeDepth?.(depth);
  if (depth > MAX_DEPTH) return unresolved(segments, true);
  if (index >= segments.length) {
    const origin = classify(node, context, modules, seen, depth + 1);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  const found =
    node.type === "ObjectExpression" || node.type === "ArrayExpression"
      ? { object: node, variables: binding?.variables ?? [], base: binding?.base ?? [] }
      : literalContainer(node, context, seen, true);
  if (found?.hitDepth) return unresolved(segments, true);
  if (!found) {
    const origin = classify(node, context, modules, seen, depth + 1);
    const rest = segments.slice(index);
    if (origin.status === SDK) return sdk(origin.segments.concat(rest));
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (seen.has(found.object)) return unresolved(segments);
  const next = new Set(seen).add(found.object);
  const segment = segments[index];
  if (segment == null) return unresolved(segments);
  const base = found.base.concat(segment);
  const path = found.base.concat(segments.slice(index));
  const value =
    found.object.type === "ArrayExpression"
      ? readArraySlot(found, segment, path, context)
      : lookup(found, segment, context, path);
  if (value === undefined) return unresolved(segments);
  if (value === null) return other();
  return read(
    unwrap(value),
    segments,
    index + 1,
    tools,
    next,
    {
      variables: found.variables,
      base,
    },
    depth + 1,
  );
}

function readArraySlot(found, segment, path, context) {
  if (!arrayIndex(segment)) return null;
  const lengthPath = found.base.concat("length");
  if (
    found.variables.some(
      (v) => propertyBlocked(v, path, context) || propertyBlocked(v, lengthPath, context),
    )
  ) {
    return undefined;
  }
  return arraySlot(found.object, Number(segment));
}

function objectPath(root, segments, context, modules, seen, classify, depth = 0) {
  const found = literalContainer(root, context, seen, true);
  if (!found) return null;
function objectPath(root, segments, seen, tools, depth = 0) {
  const found = objectExpression(root, tools.context, seen);
  if (!found) {
    const { context } = tools;
    const variable = root?.type === "Identifier" ? resolveVariable(root, context) : null;
    return variable &&
      isExternalBinding(root, context) &&
      propertyBlocked(variable, segments, context)
      ? unresolved(segments)
      : null;
  }
  if (found.hitDepth) return unresolved(segments, true);
  return read(found.object, segments, 0, tools, seen, found, depth);
}

function memberOrigin(node, context, modules, seen, classify, depth = 0, observeDepth) {
  const peeled = pathOf(node, context, false);
  const origin = classify(peeled.root, context, modules, seen, depth + 1);
  if (origin.status !== OTHER)
    return { ...origin, segments: origin.segments.concat(peeled.segments) };
  if (peeled.segments.length > 0) {
    const member = objectPath(
      peeled.root,
      peeled.segments,
      seen,
      { context, modules, classify, observeDepth },
      depth + 1,
    );
    if (member?.status === SDK) return sdk(member.segments);
    if (member?.status === UNKNOWN) return { ...unknown(), hitDepth: member.hitDepth };
    if (member) return other();
  }
  return origin;
}

module.exports = {
  literalContainer,
  lookup,
  memberOrigin,
  objectPath,
  externalDestructureHops,
};
