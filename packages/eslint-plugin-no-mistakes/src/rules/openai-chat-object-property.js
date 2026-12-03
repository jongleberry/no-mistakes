"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { arrayIndex, arraySlot, awaitedChoices } = require("./openai-chat-array");
const { declarationKey, MAX_DEPTH, UNKNOWN } = require("./openai-chat-path");
const { arrayPropertyBlocked, propertyBlocked } = require("./openai-chat-writes");

function branches(node) {
  return (
    node.type === "ConditionalExpression" ||
    (node.type === "LogicalExpression" && node.operator === "??")
  );
}

function literalContainer(node, context, seen, includeArray = false, variables = [], depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node) return null;
  if (depth > MAX_DEPTH) return { hitDepth: true };
  if (includeArray && node.type === "AssignmentExpression" && node.operator === "=")
    return literalContainer(node.right, context, seen, includeArray, variables, depth + 1);
  if (
    node.type === "ObjectExpression" ||
    (includeArray &&
      (node.type === "ArrayExpression" ||
        branches(node) ||
        (node.type === "AwaitExpression" &&
          awaitedChoices(node, context, depth).some((choice) => choice.node))))
  ) {
    return {
      object: node,
      tracks: variables.length ? [{ variables, base: [] }] : [],
      depth,
    };
  }
  if (seen.has(node)) return null;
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

function tracksBlocked(tracks, tail, context, checkLength = false, shallowOnly = false) {
  return tracks.some(({ variables, base, arrayBase }) => {
    const path = base.concat(tail);
    const lengthPath = base.concat("length");
    if (!checkLength)
      return variables.some((v) =>
        arrayBase
          ? arrayPropertyBlocked(v, path, context, { base: arrayBase, shallowOnly })
          : propertyBlocked(v, path, context, new Set(), false, shallowOnly),
      );
    return variables.some(
      (v) =>
        arrayPropertyBlocked(v, path, context, { base, shallowOnly }) ||
        arrayPropertyBlocked(v, lengthPath, context, { base }),
    );
  });
}

// A later data property wins. A spread, `__proto__`, getter, write, or unknown key does not.
function lookup(found, name, context, shallowOnly = false) {
  if (tracksBlocked(found.tracks, [name], context, false, shallowOnly)) return undefined;
  let value = null;
  let blocked = false;
  let getter = false;
  for (const prop of found.object.properties) {
    if (prop.type === "SpreadElement") {
      blocked = true;
      continue;
    }
    const key = declarationKey(prop, context);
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
    receiver = unwrapSequence(unwrapExpression(alias.defs[0].node.init));
    depth += 1;
  }
  return variables;
}

function indexedWritesBlock(variables, segments, firstIndex, context, external) {
  const namespace =
    firstIndex === 0 &&
    variables.some((source) =>
      source?.defs.some((def) => def.node?.type === "ImportNamespaceSpecifier"),
    );
  const externalIndexStart = firstIndex + Number(namespace);
  return segments.slice(0, MAX_DEPTH).some(
    (segment, index) =>
      index >= externalIndexStart &&
      (segment == null || arrayIndex(segment)) &&
      variables.some((source) =>
        arrayPropertyBlocked(source, segments, context, {
          base: segments.slice(0, index),
          skipReorderOnly: external,
          externalIndexStart,
        }),
      ),
  );
}

function indexedSuffix(segments, index) {
  while (index < segments.length && arrayIndex(segments[index])) index += 1;
  return segments.slice(index);
}

function unresolved(segments, hitDepth = false, unresolvedTail) {
  return { status: UNKNOWN, segments, hitDepth, evidence: unresolvedTail ? [unresolvedTail] : [] };
}

function indexedDepthTail(segments, index, fromArraySlot = false) {
  if (fromArraySlot) return indexedSuffix(segments, index);
  const pending = segments.findIndex((key, position) => position >= index && arrayIndex(key));
  return pending < 0 ? undefined : indexedSuffix(segments, pending + 1);
}

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

module.exports = {
  branches,
  importedAliases,
  indexedDepthTail,
  indexedSuffix,
  indexedWritesBlock,
  literalContainer,
  lookup,
  readArraySlot,
  tracksBlocked,
  unresolved,
  unwrap,
};
