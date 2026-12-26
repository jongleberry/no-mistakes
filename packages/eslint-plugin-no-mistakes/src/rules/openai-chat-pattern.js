"use strict";

const { defaultPresence, recordPropertyDefault } = require("./openai-chat-default-presence");
const { arrayContainer, arraySlot } = require("./openai-chat-array");
const { arrayElementOrigin, bindingPattern, patternSegment } = require("./openai-chat-iterable");
const {
  isProperPrefix,
  matchKind,
  missingHead,
  missingHeadInPath,
} = require("./openai-chat-match");
const { conditionalProperty } = require("./openai-chat-conditional-property");
const { literalContainer, lookup } = require("./openai-chat-object-property");
const { externalSource } = require("./openai-chat-external-binding");
const { OTHER, SDK, UNKNOWN } = require("./openai-chat-path");
const { arrayPropertyBlocked } = require("./openai-chat-writes");

function arrayElementNode(source, index, context) {
  const container = arrayContainer(source, context);
  if (!container || container.variables.some((v) => arrayPropertyBlocked(v, [], context))) {
    return undefined;
  }
  return arraySlot(container.array, index);
}

function propertyValue(root, name, context, shallowOnly = false) {
  if (root === "unresolved") return root;
  if (!root || typeof name !== "string") return null;
  const found = literalContainer(root, context, new Set());
  if (!found) return null;
  if (found.hitDepth) return "unresolved";
  const value = lookup(found, name, context, shallowOnly);
  if (value === undefined) return "unresolved";
  return value || "missing";
}

function markDefinedDefaults(pattern, source, context, defaultStates, offset = 0) {
  if (!pattern || !source) return;
  if (pattern.type === "ArrayPattern") {
    for (let index = 0; index < pattern.elements.length; index += 1) {
      const element = pattern.elements[index];
      if (!element) continue;
      if (element.type === "RestElement") {
        if (element.argument.type === "ArrayPattern") {
          markDefinedDefaults(element.argument, source, context, defaultStates, offset + index);
        }
        continue;
      }
      const value = arrayElementNode(source, offset + index, context);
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
  const container = arrayContainer(right, context);
  if (
    !container ||
    container.variables.some((v) => arrayPropertyBlocked(v, [], context)) ||
    container.array.elements.length === 0
  ) {
    return;
  }
  markCommonDefaults(pattern, container.array.elements, context, defaultStates);
}

function markCommonDefaults(pattern, values, context, defaultStates) {
  let common = null;
  for (const element of values) {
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
  if (common) for (const [node, state] of common) defaultStates.set(node, state);
}

function tracedProperty(source, name, segments, status, tools) {
  const conditional = conditionalProperty(source, name, tools, { literalContainer, lookup });
  if (conditional) return conditional;
  const next = segments.concat(name);
  const property = propertyValue(source, name, tools.context, tools.selectedPathsChecked);
  if (property === "missing") return null;
  if (property === "unresolved") return { segments: next, status: UNKNOWN, source: property };
  if (!property) {
    if (status === OTHER && externalSource(source, tools.context)) {
      return { segments: next, status, source: "external" };
    }
    return { segments: next, status, source: source && status === UNKNOWN ? "unresolved" : null };
  }
  const combined = tools.combine(property, tools.context, tools.modules);
  return { segments: combined.segments, status: combined.status, source: property };
}

function walkPattern(pattern, segments, status, source, tools) {
  if (pattern.type === "ArrayPattern") {
    markDefinedDefaults(pattern, source, tools.context, tools.defaultStates);
    if (
      source &&
      !arrayContainer(source, tools.context) &&
      tools.combine(source, tools.context, tools.modules).status === SDK
    ) {
      return;
    }
    const elements =
      source && arrayElementOrigin(source, tools.context, tools.modules, tools.classify);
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
      // An unknown object alone gives no evidence of SDK use. Check any later chain on the copy.
      if (status === UNKNOWN && segments.length === 0) continue;
      if (status !== OTHER && isProperPrefix(segments, tools.chain))
        tools.emit(prop, "hole", status);
      continue;
    }
    const name = patternSegment(prop, tools.context);
    if (name == null) {
      if (status === OTHER && externalSource(source, tools.context)) continue;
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
    recordPropertyDefault(prop.value, traced, tools);
    if (!traced) continue;
    const kind = matchKind(traced.segments, tools.chain);
    if (
      kind === "none" &&
      traced.status === UNKNOWN &&
      (tools.selectedPathsChecked
        ? missingHeadInPath(traced.segments, tools.chain)
        : missingHead(traced.segments, tools.chain))
    ) {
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

module.exports = {
  markCommonDefaults,
  markDefinedDefaults,
  markForOfDefaults,
  walkPattern,
};
