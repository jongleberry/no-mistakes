"use strict";

const { unwrapExpression } = require("./async-ast");
const { patternSegment } = require("./openai-chat-iterable");
const { MAX_DEPTH } = require("./openai-chat-path");

function matchKind(segments, chain) {
  if (segments.length < chain.length) return "none";
  let hole = false;
  let exact = false;
  for (let start = 0; start <= segments.length - chain.length; start += 1) {
    let mismatch = false;
    let dynamic = false;
    for (let index = 0; index < chain.length; index += 1) {
      const segment = segments[start + index];
      if (segment == null) dynamic = true;
      else if (segment !== chain[index]) {
        mismatch = true;
        break;
      }
    }
    if (mismatch) continue;
    if (dynamic) hole = true;
    else exact = true;
  }
  if (exact) return "violation";
  return hole ? "hole" : "none";
}

function missingHead(segments, chain) {
  if (segments.length === 0) return false;
  for (let offset = 1; offset < chain.length; offset += 1) {
    const tail = chain.slice(offset);
    if (segments.length < tail.length) continue;
    if (tail.every((segment, index) => segments[index] === segment)) return true;
  }
  return false;
}

function matchesUncertainChain(value, chain) {
  return (
    missingHead(value.segments, chain) ||
    Boolean(
      value.evidence?.some((path) => matchKind(path, chain) !== "none" || missingHead(path, chain)),
    )
  );
}

function unwrapPattern(node) {
  let current = node;
  while (current?.type === "AssignmentPattern") current = current.left;
  return current;
}

function collectObjectReadPaths(pattern, context, prefix, paths, depth = 0) {
  if (pattern?.type !== "ObjectPattern" || depth >= MAX_DEPTH) {
    paths.push(prefix);
    return;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") paths.push(prefix);
    else {
      const path = prefix.concat(patternSegment(prop, context));
      collectObjectReadPaths(unwrapPattern(prop.value), context, path, paths, depth + 1);
    }
  }
}

function segmentsMayMatch(segments, chain) {
  const target = chain[chain.length - 1];
  return segments.some((segment) => segment == null || segment === target);
}

function patternMayMatch(node, chain) {
  const pattern = unwrapPattern(node);
  if (pattern?.type === "ArrayPattern") {
    return pattern.elements.some((element) =>
      patternMayMatch(element?.type === "RestElement" ? element.argument : element, chain),
    );
  }
  if (pattern?.type !== "ObjectPattern") return false;
  const target = chain[chain.length - 1];
  return pattern.properties.some((prop) => {
    if (prop.type === "RestElement" || prop.computed) return true;
    const key = unwrapExpression(prop.key);
    const name = key.type === "Identifier" ? key.name : String(key.value);
    return name === target || patternMayMatch(prop.value, chain);
  });
}

function isProperPrefix(segments, chain) {
  if (segments.length >= chain.length) return false;
  return segments.every((segment, index) => segment == null || segment === chain[index]);
}

module.exports = {
  matchKind,
  missingHead,
  matchesUncertainChain,
  collectObjectReadPaths,
  isProperPrefix,
  patternMayMatch,
  segmentsMayMatch,
};
