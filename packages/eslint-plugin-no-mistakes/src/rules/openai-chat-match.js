"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { patternSegment } = require("./openai-chat-iterable");
const { literalContainer } = require("./openai-chat-object-property");
const { MAX_DEPTH, UNKNOWN, merge, other, pathOf, unknown } = require("./openai-chat-path");
const { arrayPropertyBlocked, propertyBlocked } = require("./openai-chat-writes");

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

function missingHeadInPath(segments, chain) {
  return segments.some((_, index) => missingHead(segments.slice(index), chain));
}

function matchesUncertainChain(value, chain) {
  return (
    missingHead(value.segments, chain) ||
    Boolean(
      value.evidence?.some(
        (path) => matchKind(path, chain) !== "none" || missingHeadInPath(path, chain),
      ),
    )
  );
}

function unwrapPattern(node) {
  let current = node;
  while (current?.type === "AssignmentPattern") current = current.left;
  return current;
}

function objectReadPaths(pattern, { context, chain }, prefix = [], paths = [], depth = 0) {
  if (pattern?.type !== "ObjectPattern" || depth >= MAX_DEPTH) {
    if (
      depth >= MAX_DEPTH ||
      pattern?.type === "ArrayPattern" ||
      prefix.includes(null) ||
      matchKind(prefix, chain) !== "none" ||
      missingHeadInPath(prefix, chain)
    ) {
      paths.push(prefix);
    }
    return paths;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") paths.push(prefix);
    else {
      const path = prefix.concat(patternSegment(prop, context));
      objectReadPaths(unwrapPattern(prop.value), { context, chain }, path, paths, depth + 1);
    }
  }
  return paths;
}

function objectArrayPaths(pattern, context, prefix = [], depth = 0) {
  if (depth >= MAX_DEPTH || !pattern) return [];
  if (pattern.type === "ArrayPattern") return [prefix];
  if (pattern.type !== "ObjectPattern") return [];
  return pattern.properties.flatMap((prop) =>
    prop.type === "RestElement"
      ? []
      : objectArrayPaths(
          unwrapPattern(prop.value),
          context,
          prefix.concat(patternSegment(prop, context)),
          depth + 1,
        ),
  );
}

function selectedValueWritten(value, paths, context, depth = 0, arrayPaths = []) {
  if (!value || paths.length === 0 || depth > MAX_DEPTH) return false;
  const { root, segments } = pathOf(value, context, false);
  const selected = segments.length ? paths.map((path) => segments.concat(path)) : paths;
  const arrays = segments.length ? arrayPaths.map((path) => segments.concat(path)) : arrayPaths;
  if (root?.type === "ConditionalExpression") {
    return (
      selectedValueWritten(root.consequent, selected, context, depth + 1, arrays) ||
      selectedValueWritten(root.alternate, selected, context, depth + 1, arrays)
    );
  }
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  if (selected.some((path) => propertyBlocked(variable, path, context))) return true;
  if (arrays.some((path) => arrayPropertyBlocked(variable, path, context, { base: path })))
    return true;
  const init = stableVariable(root, context)?.defs[0].node.init;
  return selectedValueWritten(init, selected, context, depth + 1, arrays);
}

function bindingOrigin(values, { context, modules, classify }) {
  let acc = null;
  for (const value of values) {
    if (value === undefined) return unknown();
    const origin = value ? classify(value, context, modules) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc ?? other();
}

function singleLiteralObject(values, context) {
  const source = values.length === 1 ? values[0] : null;
  return literalContainer(source, context, new Set())?.object ? source : null;
}

function isConstructedRow(node, context, depth = 0) {
  if (node?.type === "NewExpression") return true;
  if (node?.type !== "Identifier" || depth >= MAX_DEPTH) return false;
  const init = stableVariable(node, context)?.defs[0].node.init;
  return isConstructedRow(unwrapSequence(unwrapExpression(init)), context, depth + 1);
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
  bindingOrigin,
  isConstructedRow,
  matchKind,
  missingHead,
  missingHeadInPath,
  matchesUncertainChain,
  objectReadPaths,
  objectArrayPaths,
  isProperPrefix,
  patternMayMatch,
  selectedValueWritten,
  singleLiteralObject,
  segmentsMayMatch,
};
