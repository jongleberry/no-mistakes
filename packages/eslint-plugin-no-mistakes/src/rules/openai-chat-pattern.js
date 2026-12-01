"use strict";

const { bindingPattern, patternSegment } = require("./openai-chat-iterable");
const { isProperPrefix, matchKind, missingHead } = require("./openai-chat-match");
const { tracedProperty } = require("./openai-chat-object");
const { OTHER, UNKNOWN } = require("./openai-chat-path");

function walkPattern(pattern, segments, status, source, tools) {
  if (pattern.type === "ArrayPattern") {
    for (const element of pattern.elements) {
      if (!element) continue;
      if (element.type === "RestElement") {
        // The rest array's elements are the same values. An object pattern is not.
        if (element.argument.type === "ArrayPattern") {
          walkPattern(element.argument, segments, status, null, tools);
        }
        continue;
      }
      const nested = bindingPattern(element);
      if (nested) walkPattern(nested, segments, status, null, tools);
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
