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
const { propertyValue, tracedProperty } = require("./openai-chat-object");
const { OTHER, SDK, UNKNOWN } = require("./openai-chat-path");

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

function isDefinedValue(node, context, seen = new Set()) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node)) return false;
  if (DEFINED_TYPES.has(node.type)) return true;
  if (node.type === "UnaryExpression") return node.operator !== "void";
  if (node.type !== "Identifier" || node.name === "undefined") return false;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return false;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return false;
  return isDefinedValue(def.node.init, context, new Set(seen).add(node));
}

function arrayElementNode(source, index, context) {
  const array = arrayExpression(source, context, new Set());
  if (!array || index >= array.elements.length) return null;
  for (let i = 0; i <= index; i += 1) {
    if (array.elements[i]?.type === "SpreadElement") return null;
  }
  return array.elements[index] || null;
}

function markDefinedDefaults(pattern, source, context, skippedDefaults) {
  if (!pattern || !source) return;
  if (pattern.type === "ArrayPattern") {
    for (let index = 0; index < pattern.elements.length; index += 1) {
      const element = pattern.elements[index];
      if (!element || element.type === "RestElement") continue;
      const value = arrayElementNode(source, index, context);
      if (!value || !isDefinedValue(value, context)) continue;
      if (element.type === "AssignmentPattern") skippedDefaults.add(element);
      markDefinedDefaults(bindingPattern(element), value, context, skippedDefaults);
    }
    return;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") continue;
    const name = patternSegment(prop, context);
    if (name === undefined) continue;
    const value = propertyValue(source, name, context);
    if (typeof value !== "object" || !value || !isDefinedValue(value, context)) continue;
    if (prop.value.type === "AssignmentPattern") skippedDefaults.add(prop.value);
    markDefinedDefaults(bindingPattern(prop.value), value, context, skippedDefaults);
  }
}

function walkPattern(pattern, segments, status, source, tools) {
  if (pattern.type === "ArrayPattern") {
    markDefinedDefaults(pattern, source, tools.context, tools.skippedDefaults);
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

module.exports = { markDefinedDefaults, walkPattern };
