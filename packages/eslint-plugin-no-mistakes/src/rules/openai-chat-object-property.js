"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const {
  isReassigned,
  resolveVariable,
  stableVariable,
  staticImportSource,
} = require("./async-target-bindings");
const { arrayIndex, arraySlot, awaitedChoices } = require("./openai-chat-array");
const { singleInit } = require("./openai-chat-callable");
const { defaultPresence } = require("./openai-chat-default-presence");
const {
  declarationKey,
  MAX_DEPTH,
  merge,
  other,
  SDK,
  unknown,
  UNKNOWN,
} = require("./openai-chat-path");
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

function conditionalProperty(node, name, tools) {
  const condition = unwrapSequence(unwrapExpression(node));
  if (condition?.type !== "ConditionalExpression") return null;
  const { context, modules, combine } = tools;
  const select = (branch) => {
    if (branch == null) return branch;
    const object = literalContainer(branch, context, new Set());
    return object?.object ? lookup(object, name, context) : undefined;
  };
  const left = select(condition.consequent);
  const right = select(condition.alternate);
  if ((left === null && right === null) || (left === undefined && right === undefined)) return null;
  const originOf = (value) =>
    value === null ? other() : value === undefined ? unknown() : combine(value, context, modules);
  const leftOrigin = originOf(left);
  const rightOrigin = originOf(right);
  const origin = merge(leftOrigin, rightOrigin);
  if (origin.status === UNKNOWN) {
    const sdkBranch = [leftOrigin, rightOrigin].find((branch) => branch.status === SDK);
    if (sdkBranch) origin.segments = sdkBranch.segments;
  }
  const leftPresence = left === null ? "missing" : defaultPresence(left, context);
  const rightPresence = right === null ? "missing" : defaultPresence(right, context);
  return {
    ...origin,
    presence: leftPresence === rightPresence ? leftPresence : "uncertain",
    source: { type: "ConditionalExpression", consequent: left, alternate: right },
  };
}

function externalDestructureHops(node, def, context, modules, remaining) {
  const prop = def.name?.parent;
  if (prop?.type !== "Property" || prop.parent?.type !== "ObjectPattern" || prop.value !== def.name)
    return null;
  if (def.node?.id !== prop.parent || isReassigned(node, context)) return null;
  const name = declarationKey(prop, context);
  let init = unwrapSequence(unwrapExpression(def.node.init));
  for (let hops = 1; name != null && init?.type === "Identifier" && hops <= remaining; hops += 1) {
    const variable = resolveVariable(init, context);
    if (!variable || variable.defs.length !== 1 || propertyBlocked(variable, [name], context))
      return null;
    const source = staticImportSource(variable.defs[0]);
    if (source) return modules.has(source) ? null : hops;
    init = unwrapSequence(unwrapExpression(singleInit(init, context)));
  }
  return null;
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

function indexedSuffix(segments, index) {
  while (index < segments.length && arrayIndex(segments[index])) index += 1;
  return segments.slice(index);
}

module.exports = {
  branches,
  conditionalProperty,
  importedAliases,
  indexedSuffix,
  literalContainer,
  lookup,
  externalDestructureHops,
  readArraySlot,
  tracksBlocked,
};
