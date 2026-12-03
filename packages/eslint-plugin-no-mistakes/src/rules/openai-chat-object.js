"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { arrayPropertyBlocked, propertyBlocked } = require("./openai-chat-writes");
const {
  arrayIndex,
  arrayOperands,
  arraySlot,
  awaitedChoices,
  isKnownLiteralArray,
} = require("./openai-chat-array");
const {
  branches,
  literalContainer,
  lookup,
  tracksBlocked,
} = require("./openai-chat-object-property");
const { isExternalBinding } = require("./openai-chat-external-binding");
const {
  MAX_DEPTH,
  OTHER,
  SDK,
  UNKNOWN,
  sdk,
  other,
  unknown,
  combineReadBranches,
  pathOf,
} = require("./openai-chat-path");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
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
  const tailEvidence = tools.fromArraySlot ? indexedSuffix(segments, index) : undefined;
  if (depth > MAX_DEPTH) return unresolved(segments, true, tailEvidence);
  if (index >= segments.length) {
    if (tracksBlocked(tracks, [], context)) return unresolved(segments);
    const origin = classify(node, context, modules, seen, depth + 1);
    if (origin.status === SDK) return sdk(origin.segments);
    if (origin.status === UNKNOWN) return unresolved(segments);
    return other();
  }
  if (branches(node) || node.type === "AwaitExpression") {
    const choices =
      node.type === "AwaitExpression"
        ? awaitedChoices(node, context, depth)
        : arrayOperands(node, context).map((node) => ({ node, depth: depth + 1, variables: [] }));
    const fromArraySlot =
      tools.fromArraySlot ||
      (arrayIndex(segments[index]) &&
        choices.some((choice) => isKnownLiteralArray(choice.node, context, choice.depth)));
    const results = choices.map((choice) => {
      if (!choice.node)
        return unresolved(
          segments,
          false,
          fromArraySlot ? indexedSuffix(segments, index) : undefined,
        );
      const nextTracks = choice.variables.length
        ? tracks.concat({ variables: choice.variables, base: [] })
        : tracks;
      return read(
        unwrap(choice.node),
        segments,
        index,
        { ...tools, fromArraySlot },
        seen,
        nextTracks,
        choice.depth,
      );
    });
    return results.reduce((left, right) => combineReadBranches(left, right, segments));
  }
  const inner = literalContainer(node, context, seen, true, [], depth);
  if (inner?.hitDepth) return unresolved(segments, true, tailEvidence);
  if (inner) observeDepth?.(inner.depth);
  if (!inner) {
    const origin = classify(node, context, modules, seen, depth + 1);
    const rest = segments.slice(index);
    if (origin.status === UNKNOWN || tracksBlocked(tracks, rest, context))
      return unresolved(
        segments,
        false,
        tools.fromArraySlot ? indexedSuffix(segments, index) : undefined,
      );
    if (origin.status === SDK) return sdk(origin.segments.concat(rest));
    return other();
  }
  const found = { ...inner, tracks: tracks.concat(inner.tracks) };
  if (branches(found.object) || found.object.type === "AwaitExpression")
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
  if (value === undefined) {
    const origin = unresolved(
      segments,
      false,
      indexed ? indexedSuffix(segments, index + 1) : undefined,
    );
    if (tools.fromArraySlot && !fromArraySlot) origin.evidence.push(segments.slice(index));
    return origin;
  }
  if (value === null) return other();
  const nextTracks = found.tracks.map(({ variables, base, arrayBase }) => ({
    variables,
    base: base.concat(segment),
    arrayBase: fromArraySlot && arrayIndex(segment) ? base : arrayBase,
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
  const indexed = arrayIndex(segment);
  if (tracksBlocked(found.tracks, [segment], context, indexed, true)) return undefined;
  return indexed ? arraySlot(found.object, Number(segment)) : null;
}

function importedAliases(receiver, context, depth) {
  const variables = [];
  while (receiver?.type === "Identifier" && depth <= MAX_DEPTH) {
    variables.push(resolveVariable(receiver, context));
    const alias = stableVariable(receiver, context);
    if (!alias) break;
    receiver = unwrap(alias.defs[0].node.init);
    depth += 1;
  }
  return variables;
}

function objectPath(root, segments, seen, tools, depth = 0) {
  const { context } = tools;
  const found = literalContainer(root, context, seen, true, [], depth);
  if (!found) {
    const receiver = unwrap(root);
    const variable = receiver?.type === "Identifier" ? resolveVariable(receiver, context) : null;
    const firstIndex = segments.findIndex((segment) => segment == null || arrayIndex(segment));
    const budget = { remaining: MAX_DEPTH - depth };
    const external =
      firstIndex >= 0 && variable && resolveModuleBinding(receiver, context, new Set(), budget);
    if (budget.hitDepth) return unresolved(segments, true, indexedSuffix(segments, firstIndex + 1));
    const variables = external ? importedAliases(receiver, context, depth) : [variable];
    if (
      variable &&
      firstIndex >= 0 &&
      (external || firstIndex === 0) &&
      segments.slice(0, MAX_DEPTH).some(
        (segment, index) =>
          index >= firstIndex &&
          (segment == null || arrayIndex(segment)) &&
          variables.some((source) =>
            arrayPropertyBlocked(source, segments, context, {
              base: segments.slice(0, index),
              skipRootReorder: Boolean(external) && index === firstIndex,
            }),
          ),
      )
    )
      return unresolved(segments, false, indexedSuffix(segments, firstIndex + 1));
    return receiver?.type === "Identifier" &&
      isExternalBinding(receiver, context) &&
      propertyBlocked(resolveVariable(receiver, context), segments, context)
      ? unresolved(segments)
      : null;
  }
  if (found.hitDepth)
    return unresolved(
      segments,
      true,
      arrayIndex(segments[0]) ? indexedSuffix(segments, 0) : undefined,
    );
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

module.exports = { memberOrigin, objectPath };
