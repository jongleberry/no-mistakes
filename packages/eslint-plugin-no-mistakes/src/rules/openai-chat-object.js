"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const {
  isReassigned,
  resolveVariable,
  stableVariable,
  staticImportSource,
} = require("./async-target-bindings");
const { arrayIndex, arraySlot, isKnownLiteralArray } = require("./openai-chat-array");
const { defaultPresence, nullishOperands } = require("./openai-chat-default-presence");
const { singleInit } = require("./openai-chat-callable");
const { lookup, tracksBlocked } = require("./openai-chat-object-property");
const { propertyBlocked } = require("./openai-chat-writes");
const { isExternalBinding } = require("./openai-chat-external-binding");
const {
  MAX_DEPTH,
  OTHER,
  SDK,
  UNKNOWN,
  declarationKey,
  sdk,
  other,
  unknown,
  combineReadBranches,
  merge,
  pathOf,
} = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function branches(node) {
  return (
    node.type === "ConditionalExpression" ||
    (node.type === "LogicalExpression" && node.operator === "??")
  );
}

function literalContainer(node, context, seen, includeArray = false, variables = [], depth = 0) {
  node = unwrap(node);
  if (!node) return null;
  if (depth > MAX_DEPTH) return { hitDepth: true };
  if (
    node.type === "ObjectExpression" ||
    (includeArray && (node.type === "ArrayExpression" || branches(node)))
  ) {
    return {
      object: node,
      tracks: variables.length ? [{ variables, base: [] }] : [],
      depth,
    };
  }
  if (seen.has(node)) return null;
  if (
    includeArray &&
    node.type === "AwaitExpression" &&
    isKnownLiteralArray(node.argument, context, depth + 1)
  )
    return literalContainer(node.argument, context, seen, includeArray, variables, depth + 1);
  if (node.type !== "Identifier") return null;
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

function conditionalProperty(node, name, tools) {
  const condition = unwrap(node);
  if (condition?.type !== "ConditionalExpression") return null;
  const { context, modules, combine } = tools;
  const select = (branch) => {
    const object = literalContainer(branch, context, new Set());
    return object?.object ? lookup(object, name, context) : null;
  };
  const left = select(condition.consequent);
  const right = select(condition.alternate);
  if (!left || !right) return null;
  const origin = merge(combine(left, context, modules), combine(right, context, modules));
  const leftPresence = defaultPresence(left, context);
  const rightPresence = defaultPresence(right, context);
  return {
    ...origin,
    presence: leftPresence === rightPresence ? leftPresence : "uncertain",
    source: origin.status === UNKNOWN ? "unresolved" : null,
  };
}

function externalDestructureHops(node, def, context, modules, remaining) {
  const prop = def.name?.parent;
  if (prop?.type !== "Property" || prop.parent?.type !== "ObjectPattern" || prop.value !== def.name)
    return null;
  if (def.node?.id !== prop.parent || isReassigned(node, context)) return null;
  const name = declarationKey(prop, context);
  let init = unwrap(def.node.init);
  for (let hops = 1; name != null && init?.type === "Identifier" && hops <= remaining; hops += 1) {
    const variable = resolveVariable(init, context);
    if (!variable || variable.defs.length !== 1 || propertyBlocked(variable, [name], context))
      return null;
    const source = staticImportSource(variable.defs[0]);
    if (source) return modules.has(source) ? null : hops;
    init = unwrap(singleInit(init, context));
  }
  return null;
}

function unresolved(segments, hitDepth = false, unresolvedTail) {
  return { status: UNKNOWN, segments, hitDepth, evidence: unresolvedTail ? [unresolvedTail] : [] };
}

function indexedSuffix(segments, index) {
  while (index < segments.length && arrayIndex(segments[index])) index += 1;
  return segments.slice(index);
}

function read(node, segments, index, tools, seen, tracks = [], depth = 0) {
  const { context, modules, classify, observeDepth } = tools;
  observeDepth?.(depth);
  if (depth > MAX_DEPTH) return unresolved(segments, true);
  if (index >= segments.length) {
    if (tracksBlocked(tracks, [], context)) return unresolved(segments);
    const origin = classify(node, context, modules, seen, depth + 1);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (branches(node)) {
    const choices =
      node.type === "ConditionalExpression"
        ? [node.consequent, node.alternate]
        : nullishOperands(node, context);
    const [left, right] = choices.map((choice) =>
      read(unwrap(choice), segments, index, tools, seen, tracks, depth + 1),
    );
    return combineReadBranches(left, right, segments);
  }
  const inner = literalContainer(node, context, seen, true, [], depth);
  if (inner?.hitDepth) return unresolved(segments, true);
  if (inner) observeDepth?.(inner.depth);
  if (!inner) {
    const origin = classify(node, context, modules, seen, depth + 1);
    const rest = segments.slice(index);
    if (origin.status === UNKNOWN || tracksBlocked(tracks, rest, context))
      return unresolved(segments, false, tools.fromArraySlot ? rest : undefined);
    if (origin.status === SDK) return sdk(origin.segments.concat(rest));
    return other();
  }
  const found = { ...inner, tracks: tracks.concat(inner.tracks) };
  if (branches(found.object))
    return read(found.object, segments, index, tools, seen, found.tracks, found.depth);
  if (seen.has(found.object)) return unresolved(segments);
  const next = new Set(seen).add(found.object);
  const segment = segments[index];
  const fromArraySlot = found.object.type === "ArrayExpression";
  const indexed = tools.fromArraySlot || fromArraySlot;
  const value = fromArraySlot
    ? readArraySlot(found, segment, context)
    : segment == null
      ? undefined
      : lookup(found, segment, context, true);
  if (value === undefined)
    return unresolved(segments, false, indexed ? indexedSuffix(segments, index + 1) : undefined);
  if (value === null) return other();
  const nextTracks = found.tracks.map(({ variables, base }) => ({
    variables,
    base: base.concat(segment),
  }));
  return read(
    unwrap(value),
    segments,
    index + 1,
    { ...tools, fromArraySlot: indexed },
    next,
    nextTracks,
    found.depth + 1,
  );
}

function readArraySlot(found, segment, context) {
  if (segment == null) return undefined;
  if (!arrayIndex(segment)) return null;
  if (tracksBlocked(found.tracks, [segment], context, true, true)) return undefined;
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
  if (origin.status === SDK) return sdk(origin.segments.concat(peeled.segments));
  if (peeled.segments.length > 0 && (origin.status === OTHER || peeled.segments.some(arrayIndex))) {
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
  return origin.status === UNKNOWN
    ? { ...origin, segments: origin.segments.concat(peeled.segments) }
    : origin;
}

module.exports = {
  literalContainer,
  lookup,
  memberOrigin,
  objectPath,
  externalDestructureHops,
};
