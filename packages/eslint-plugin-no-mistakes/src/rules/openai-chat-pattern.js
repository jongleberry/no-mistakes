"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const {
  arrayElementOrigin,
  arrayExpression,
  bindingPattern,
  patternSegment,
} = require("./openai-chat-iterable");
const { isProperPrefix, matchKind, missingHead } = require("./openai-chat-match");
const { lookup, objectExpression } = require("./openai-chat-object");
const { MAX_DEPTH, OTHER, SDK, UNKNOWN } = require("./openai-chat-path");

const DEFINED_TYPES = new Set([
  "ArrayExpression",
  "ArrowFunctionExpression",
  "BinaryExpression",
  "ClassExpression",
  "FunctionExpression",
  "Literal",
  "NewExpression",
  "ObjectExpression",
  "TemplateLiteral",
  "UpdateExpression",
]);

function defaultPresence(node, context, seen = new Set(), depth = 0) {
  if (node === "unresolved") return "uncertain";
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node)) return "unknown";
  if (depth >= MAX_DEPTH) return "uncertain";
  if (DEFINED_TYPES.has(node.type)) return "defined";
  if (node.type === "UnaryExpression" && node.operator !== "void") return "defined";
  if (node.type !== "Identifier") return "unknown";
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return "unknown";
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return "unknown";
  return defaultPresence(def.node.init, context, new Set(seen).add(node), depth + 1);
}

function arrayElementNode(source, index, context) {
  const array = arrayExpression(source, context, new Set());
  if (!array) return undefined;
  for (let i = 0; i <= index && i < array.elements.length; i += 1) {
    if (array.elements[i]?.type === "SpreadElement") return undefined;
  }
  return array.elements[index] ?? null;
}

function propertyValue(root, name, context) {
  if (!root || typeof name !== "string") return null;
  const found = objectExpression(root, context, new Set());
  if (!found) return null;
  if (found.hitDepth) return "unresolved";
  const value = lookup(found, name, context);
  if (value === undefined) return "unresolved";
  return value || "missing";
}

function markDefinedDefaults(pattern, source, context, defaultStates) {
  if (!pattern || !source) return;
  if (pattern.type === "ArrayPattern") {
    for (let index = 0; index < pattern.elements.length; index += 1) {
      const element = pattern.elements[index];
      if (!element || element.type === "RestElement") continue;
      const value = arrayElementNode(source, index, context);
      const presence = defaultPresence(value, context);
      if (presence !== "unknown" && element.type === "AssignmentPattern") {
        defaultStates.set(element, presence);
      }
      if (presence === "defined") {
        markDefinedDefaults(bindingPattern(element), value, context, defaultStates);
      }
    }
    return;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") continue;
    const name = patternSegment(prop, context);
    if (name == null) continue;
    const value = propertyValue(source, name, context);
    if (!value || value === "missing") continue;
    const presence = defaultPresence(value, context);
    if (presence !== "unknown" && prop.value.type === "AssignmentPattern") {
      defaultStates.set(prop.value, presence);
    }
    if (presence === "defined") {
      markDefinedDefaults(bindingPattern(prop.value), value, context, defaultStates);
    }
  }
}

function markForOfDefaults(pattern, right, context, defaultStates) {
  if (!pattern) return;
  const array = arrayExpression(right, context, new Set());
  if (!array || array.elements.length === 0) return;
  let common = null;
  for (const element of array.elements) {
    if (!element || element.type === "SpreadElement") return;
    const elementStates = new Map();
    markDefinedDefaults(pattern, element, context, elementStates);
    if (common == null) common = elementStates;
    else {
      for (const node of common.keys()) {
        const state = elementStates.get(node);
        if (!state) common.delete(node);
        else if (state === "uncertain") common.set(node, state);
      }
    }
    if (common.size === 0) return;
  }
  for (const [node, state] of common) defaultStates.set(node, state);
}

function tracedProperty(source, name, segments, status, tools) {
  const next = segments.concat(name);
  const property = propertyValue(source, name, tools.context);
  if (property === "missing") return null;
  if (property === "unresolved") return { segments: next, status: UNKNOWN, source: null };
  if (!property) return { segments: next, status, source: null };
  const combined = tools.combine(property, tools.context, tools.modules);
  return { segments: combined.segments, status: combined.status, source: property };
}

function walkPattern(pattern, segments, status, source, tools) {
  if (pattern.type === "ArrayPattern") {
    markDefinedDefaults(pattern, source, tools.context, tools.defaultStates);
    const array = source ? arrayExpression(source, tools.context, new Set()) : null;
    if (source && !array && tools.combine(source, tools.context, tools.modules).status === SDK) {
      return;
    }
    const elements = array
      ? arrayElementOrigin(array, tools.context, tools.modules, tools.classify)
      : null;
    const elementStatus = elements ? elements.status : status;
    const elementSegments = elements ? elements.segments : segments;
    for (let index = 0; index < pattern.elements.length; index += 1) {
      const element = pattern.elements[index];
      if (!element) continue;
      if (element.type === "RestElement") {
        if (element.argument.type === "ArrayPattern") {
          walkPattern(element.argument, elementSegments, elementStatus, null, tools);
        }
        continue;
      }
      const nested = bindingPattern(element);
      if (!nested) continue;
      const slot = source ? arrayElementNode(source, index, tools.context) : undefined;
      if (slot === null) continue;
      if (slot) {
        const combined = tools.combine(slot, tools.context, tools.modules);
        if (nested.type === "ArrayPattern" && combined.status === SDK) continue;
        if (nested.type === "ObjectPattern" && combined.status === OTHER) continue;
        walkPattern(nested, combined.segments, combined.status, slot, tools);
        continue;
      }
      if (nested.type === "ArrayPattern" && elementStatus === SDK) continue;
      walkPattern(nested, elementSegments, elementStatus, null, tools);
    }
    return;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") {
      if (status !== OTHER && isProperPrefix(segments, tools.chain))
        tools.emit(prop, "hole", status);
      continue;
    }
    const name = patternSegment(prop, tools.context);
    if (name == null) {
      const next = segments.concat(null);
      const hole = matchKind(next, tools.chain);
      if (hole !== "none") tools.emit(prop, hole, status);
      const nested = bindingPattern(prop.value);
      if (nested && hole === "none") {
        walkPattern(nested, next, status === SDK ? SDK : UNKNOWN, null, tools);
      }
      continue;
    }
    const traced = tracedProperty(source, name, segments, status, tools);
    if (!traced) continue;
    if (prop.value.type === "AssignmentPattern" && traced.source) {
      const presence = defaultPresence(traced.source, tools.context);
      if (presence !== "unknown") tools.defaultStates.set(prop.value, presence);
    }
    const kind = matchKind(traced.segments, tools.chain);
    if (kind === "none" && traced.status === UNKNOWN && missingHead(traced.segments, tools.chain)) {
      tools.emit(prop, "hole", UNKNOWN);
    } else if (kind !== "none") {
      tools.emit(prop, kind, traced.status);
    }
    const nested = bindingPattern(prop.value);
    if (nested && kind === "none") {
      walkPattern(nested, traced.segments, traced.status, traced.source, tools);
    }
  }
}

function uncertainDefaultTools(tools) {
  return {
    ...tools,
    emit(node, kind, status) {
      tools.emit(node, kind, status === SDK ? UNKNOWN : status);
    },
  };
}

module.exports = { markDefinedDefaults, markForOfDefaults, uncertainDefaultTools, walkPattern };
