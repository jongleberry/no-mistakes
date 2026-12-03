"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const {
  isReassigned,
  resolveVariable,
  stableVariable,
  staticImportSource,
} = require("./async-target-bindings");
const { arrayIndex, arraySlot } = require("./openai-chat-array");
const { defaultPresence } = require("./openai-chat-default-presence");
const { singleInit } = require("./openai-chat-callable");
const { arrayPropertyBlocked, propertyBlocked } = require("./openai-chat-writes");
const { isExternalBinding } = require("./openai-chat-external-binding");
const {
  MAX_DEPTH,
  OTHER,
  SDK,
  UNKNOWN,
  computedName,
  sdk,
  other,
  unknown,
  merge,
  pathOf,
} = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function literalContainer(node, context, seen, includeArray = false, variables = [], depth = 0) {
  node = unwrap(node);
  if (!node) return null;
  if (depth > MAX_DEPTH) return { hitDepth: true };
  if (
    node.type === "ObjectExpression" ||
    (includeArray && (node.type === "ArrayExpression" || node.type === "ConditionalExpression"))
  ) {
    return {
      object: node,
      tracks: variables.length ? [{ variables, base: [] }] : [],
      depth,
    };
  }
  if (seen.has(node) || node.type !== "Identifier") return null;
  if (depth >= MAX_DEPTH) return { hitDepth: true };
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

function tracksBlocked(tracks, tail, context, checkLength = false) {
  return tracks.some(({ variables, base }) => {
    const path = base.concat(tail);
    const lengthPath = base.concat("length");
    if (!checkLength) return variables.some((v) => propertyBlocked(v, path, context));
    return variables.some(
      (v) =>
        arrayPropertyBlocked(v, path, context, { base }) ||
        arrayPropertyBlocked(v, lengthPath, context, { base }),
    );
  });
}

function staticKey(prop, context) {
  if (prop.computed) return computedName(unwrap(prop.key), context) ?? undefined;
  const key = prop.key;
  if (key.type === "Identifier") return key.name;
  if (
    key.type === "Literal" &&
    (typeof key.value === "string" ||
      typeof key.value === "number" ||
      typeof key.value === "boolean" ||
      typeof key.value === "bigint")
  ) {
    return String(key.value);
  }
  return undefined;
}

// A later data property wins. A spread, `__proto__`, getter, write, or unknown key does not.
function lookup(found, name, context, tail = [name]) {
  if (tracksBlocked(found.tracks, tail, context)) return undefined;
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

function read(node, segments, index, tools, seen, tracks = [], depth = 0) {
  const { context, modules, classify, observeDepth } = tools;
  observeDepth?.(depth);
  if (depth > MAX_DEPTH) return unresolved(segments, true);
  if (index >= segments.length) {
    const origin = classify(node, context, modules, seen, depth + 1);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (node.type === "ConditionalExpression") {
    if (tracksBlocked(tracks, segments.slice(index), context, true)) return unresolved(segments);
    const left = read(unwrap(node.consequent), segments, index, tools, seen, tracks, depth + 1);
    const right = read(unwrap(node.alternate), segments, index, tools, seen, tracks, depth + 1);
    const origin = merge(left, right);
    return origin.status === UNKNOWN
      ? unresolved(segments, left.hitDepth || right.hitDepth)
      : origin;
  }
  let found = null;
  if (node.type === "ObjectExpression" || node.type === "ArrayExpression") {
    found = { object: node, tracks, depth };
  } else {
    const inner = literalContainer(node, context, seen, true, [], depth);
    if (inner?.hitDepth) return unresolved(segments, true);
    if (inner) {
      found = { object: inner.object, tracks: tracks.concat(inner.tracks), depth: inner.depth };
    }
  }
  if (found) observeDepth?.(found.depth);
  if (!found) {
    const origin = classify(node, context, modules, seen, depth + 1);
    const rest = segments.slice(index);
    if (origin.status === SDK) return sdk(origin.segments.concat(rest));
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (found.object.type === "ConditionalExpression")
    return read(found.object, segments, index, tools, seen, found.tracks, found.depth);
  if (seen.has(found.object)) return unresolved(segments);
  const next = new Set(seen).add(found.object);
  const segment = segments[index];
  if (segment == null) return unresolved(segments);
  const tail = segments.slice(index);
  const value =
    found.object.type === "ArrayExpression"
      ? readArraySlot(found, segment, tail, context)
      : lookup(found, segment, context, tail);
  if (value === undefined) return unresolved(segments);
  if (value === null) return other();
  const nextTracks = found.tracks.map(({ variables, base }) => ({
    variables,
    base: base.concat(segment),
  }));
  return read(unwrap(value), segments, index + 1, tools, next, nextTracks, found.depth + 1);
}

function readArraySlot(found, segment, tail, context) {
  if (!arrayIndex(segment)) return null;
  if (tracksBlocked(found.tracks, tail, context, true)) return undefined;
  return arraySlot(found.object, Number(segment));
}

function objectPath(root, segments, seen, tools, depth = 0) {
  const found = literalContainer(root, tools.context, seen, true, [], depth);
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
  return read(found.object, segments, 0, tools, seen, found.tracks, found.depth);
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
