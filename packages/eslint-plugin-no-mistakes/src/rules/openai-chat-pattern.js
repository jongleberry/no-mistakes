"use strict";

const { arrayElementOrigin, bindingPattern, patternSegment } = require("./openai-chat-iterable");
const { isProperPrefix, matchKind, missingHead } = require("./openai-chat-match");
const { tracedProperty } = require("./openai-chat-object");
const { OTHER, SDK, UNKNOWN } = require("./openai-chat-path");

function walkPattern(pattern, segments, status, source, tools) {
  if (pattern.type === "ArrayPattern") {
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
