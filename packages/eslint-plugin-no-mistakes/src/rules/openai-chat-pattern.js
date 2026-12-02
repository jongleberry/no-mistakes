"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isDefinedValue, markDefinedDefaults, propertyValue } = require("./openai-chat-defaults");
const { arrayElementOrigin, bindingPattern, patternSegment } = require("./openai-chat-iterable");
const { isProperPrefix, matchKind, missingHead } = require("./openai-chat-match");
const { objectExpression, spreadIsPrimitive } = require("./openai-chat-object");
const { OTHER, SDK, UNKNOWN } = require("./openai-chat-path");
const { propertyBlocked } = require("./openai-chat-writes");

function hasPotentialSdk(node, tools, seen = new Set()) {
  const value = unwrapSequence(unwrapExpression(node));
  const found = objectExpression(value, tools.context, new Set());
  if (found) {
    if (
      seen.has(found.object) ||
      found.variables.some((variable) => propertyBlocked(variable, found.base, tools.context))
    ) {
      return true;
    }
    const next = new Set(seen).add(found.object);
    for (const prop of found.object.properties) {
      if (prop.type === "SpreadElement") {
        if (
          !spreadIsPrimitive(prop.argument, tools.context, new Set()) &&
          hasPotentialSdk(prop.argument, tools, next)
        ) {
          return true;
        }
        continue;
      }
      if (prop.kind === "get") return true;
      if (prop.kind !== "set" && hasPotentialSdk(prop.value, tools, next)) return true;
    }
    return false;
  }
  if (value.type === "ArrayExpression") {
    return value.elements.some(
      (el) => !el || el.type === "SpreadElement" || hasPotentialSdk(el, tools, seen),
    );
  }
  return tools.classify(value, tools.context, tools.modules, seen).status !== OTHER;
}

function tracedProperty(source, name, segments, status, tools) {
  const next = segments.concat(name);
  if (source && name === null) {
    const found = objectExpression(source, tools.context, new Set());
    if (found) {
      return {
        segments: next,
        status: hasPotentialSdk(source, tools) ? UNKNOWN : status,
        source: null,
      };
    }
  }
  const property = propertyValue(source, name, tools);
  if (property === "missing") return null;
  if (property === "unresolved") return { segments: next, status: UNKNOWN, source: null };
  if (!property) return { segments: next, status, source: null };
  const combined = tools.combine(property, tools.context, tools.modules);
  return { segments: combined.segments, status: combined.status, source: property };
}

function walkPattern(pattern, segments, status, source, tools) {
  if (pattern.type === "ArrayPattern") {
    markDefinedDefaults(pattern, source, tools, tools.skippedDefaults);
    const elements = source
      ? arrayElementOrigin(source, tools.context, tools.modules, tools.classify)
      : null;
    // A known client is not an array. The pattern does not read its `chat`.
    if (source && !elements && status === SDK) return;
    const elementStatus = elements ? elements.status : status;
    const elementSegments = elements ? elements.segments : segments;
    for (const element of pattern.elements) {
      if (!element) continue;
      if (element.type === "RestElement") {
        // The rest array's elements are the same values. An object pattern is not.
        if (element.argument.type === "ArrayPattern") {
          walkPattern(element.argument, elementSegments, elementStatus, null, tools);
        }
        continue;
      }
      const nested = bindingPattern(element);
      if (!nested) continue;
      // The elements are clients. Another array pattern does not read `chat`.
      if (nested.type === "ArrayPattern" && elementStatus === SDK) continue;
      walkPattern(nested, elementSegments, elementStatus, null, tools);
    }
    return;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") {
      if (status !== OTHER && isProperPrefix(segments, tools.chain)) {
        tools.emit(prop, "hole", status);
      }
      continue;
    }
    const name = patternSegment(prop, tools.context);
    if (name === undefined) continue;
    const traced = tracedProperty(source, name, segments, status, tools);
    if (traced) {
      if (
        prop.value.type === "AssignmentPattern" &&
        traced.source &&
        isDefinedValue(traced.source, tools.context)
      ) {
        tools.skippedDefaults.add(prop.value);
      }
      const kind = matchKind(traced.segments, tools.chain);
      if (
        kind === "none" &&
        traced.status === UNKNOWN &&
        missingHead(traced.segments, tools.chain)
      ) {
        tools.emit(prop, "hole", UNKNOWN);
      } else if (kind !== "none") tools.emit(prop, kind, traced.status);
      const nested = bindingPattern(prop.value);
      if (nested) {
        if (kind === "none") {
          walkPattern(nested, traced.segments, traced.status, traced.source, tools);
        }
      }
    }
  }
}

module.exports = { walkPattern };
