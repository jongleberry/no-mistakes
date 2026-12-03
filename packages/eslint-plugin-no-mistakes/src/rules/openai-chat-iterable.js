"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { arrayContainer } = require("./openai-chat-array");
const { isExternalBinding } = require("./openai-chat-origin");
const {
  MAX_DEPTH,
  OTHER,
  UNKNOWN,
  computedName,
  merge,
  other,
  pathOf,
  unknown,
} = require("./openai-chat-path");
const { singleInit } = require("./openai-chat-callable");
const { arrayPropertyBlocked } = require("./openai-chat-writes");

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}
function nestedObjectPatterns(pattern, found = []) {
  while (pattern?.type === "AssignmentPattern") pattern = pattern.left;
  if (pattern?.type === "ObjectPattern") found.push(pattern);
  else if (pattern?.type === "ArrayPattern") {
    for (const element of pattern.elements) nestedObjectPatterns(element, found);
  } else if (pattern?.type === "RestElement") nestedObjectPatterns(pattern.argument, found);
  return found;
}

function iterableWritten(
  node,
  context,
  {
    path = pathOf(node, context, false),
    depth = 0,
    includeNestedRows = false,
    skipRootReorder = false,
  } = {},
) {
  const root = unwrap(path.root);
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  const { segments } = path;
  if (
    arrayPropertyBlocked(variable, segments, context, {
      base: segments,
      includeNestedRows,
      skipRootReorder,
    })
  )
    return true;
  const init = unwrap(singleInit(root, context));
  if (init?.type !== "Identifier" && init?.type !== "MemberExpression") return false;
  if (depth >= MAX_DEPTH) return true;
  const source = pathOf(init, context, false);
  return iterableWritten(init, context, {
    path: {
      root: source.root,
      segments: source.segments.concat(segments),
    },
    depth: depth + 1,
    includeNestedRows,
    skipRootReorder,
  });
}

function memberIterableOrigin(node, context, modules, seen, classify, depth, skipRootReorder) {
  const path = pathOf(node, context, false);
  const root = unwrap(path.root);
  const budget = { remaining: MAX_DEPTH - depth };
  if (root?.type === "CallExpression") {
    const source = resolveModuleBinding(root, context, new Set(), budget)?.source;
    if (source && !modules.has(source)) return other();
  }
  const target =
    root?.type === "NewExpression" || root?.type === "CallExpression" ? unwrap(root.callee) : root;
  const targetRoot =
    target?.type === "MemberExpression" ? pathOf(target, context, false).root : target;
  const binding =
    targetRoot?.type === "Identifier"
      ? resolveModuleBinding(targetRoot, context, new Set(), budget)
      : null;
  skipRootReorder ||= Boolean(binding?.source && !modules.has(binding.source));
  if (iterableWritten(node, context, { path, skipRootReorder })) return unknown();
  if (binding || isExternalBinding(root, context, depth)) {
    const origin = classify(node, context, modules, seen, depth + 1);
    return origin.status === OTHER ? other() : unknown();
  }
  return unknown();
}

function elementOrigin(node, context, modules, seen, classify, depth = 0, skipRootReorder = false) {
  node = unwrap(node);
  if (!node || seen.has(node) || depth > MAX_DEPTH) return unknown();
  if (node.type === "CallExpression" || node.type === "NewExpression") {
    const target = node.type === "NewExpression" ? node.callee : node;
    const binding = resolveModuleBinding(node, context, new Set(), {
      remaining: MAX_DEPTH - depth,
    });
    if (binding?.source && !modules.has(binding.source)) return other();
    if (
      isExternalBinding(target, context, depth) &&
      classify(node, context, modules, seen, depth + 1).status === OTHER
    )
      return other();
  }
  if (node.type === "Identifier") {
    const binding = resolveModuleBinding(node, context, new Set(), {
      remaining: MAX_DEPTH - depth,
    });
    skipRootReorder ||= Boolean(binding?.source && !modules.has(binding.source));
    if (arrayPropertyBlocked(resolveVariable(node, context), [], context, { skipRootReorder }))
      return unknown();
    if (binding) {
      const origin = classify(node, context, modules, seen, depth + 1);
      return origin.status === OTHER ? other() : unknown();
    }
    const init = singleInit(node, context);
    if (init)
      return elementOrigin(
        init,
        context,
        modules,
        new Set(seen).add(node),
        classify,
        depth + 1,
        skipRootReorder,
      );
  }
  if (node.type === "AwaitExpression") {
    return elementOrigin(
      node.argument,
      context,
      modules,
      seen,
      classify,
      depth + 1,
      skipRootReorder,
    );
  }
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const next = new Set(seen).add(node);
    const left = node.type === "ConditionalExpression" ? node.consequent : node.left;
    const right = node.type === "ConditionalExpression" ? node.alternate : node.right;
    return merge(
      elementOrigin(left, context, modules, next, classify, depth + 1, skipRootReorder),
      elementOrigin(right, context, modules, next, classify, depth + 1, skipRootReorder),
    );
  }
  if (node.type === "MemberExpression")
    return memberIterableOrigin(node, context, modules, seen, classify, depth, skipRootReorder);
  if (node.type !== "ArrayExpression") return unknown();
  if (node.elements.length === 0) return other();
  const next = new Set(seen).add(node);
  let acc = null;
  for (const element of node.elements) {
    if (!element || element.type === "SpreadElement") return unknown();
    const origin = classify(element, context, modules, next, depth + 1);
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc;
}

function bindingPattern(node) {
  while (node?.type === "AssignmentPattern") node = node.left;
  return node?.type === "ObjectPattern" || node?.type === "ArrayPattern" ? node : null;
}

function loopElementOrigin(node, context, modules, classify) {
  return elementOrigin(node, context, modules, new Set(), classify, 0, true);
}

function patternSegment(prop, context) {
  if (!prop.computed) {
    if (prop.key.type === "Identifier") return prop.key.name;
    const value = prop.key.type === "Literal" ? prop.key.value : null;
    return typeof value === "string" || typeof value === "number" || typeof value === "bigint"
      ? String(value)
      : null;
  }
  return computedName(prop.key, context);
}

function arrayElementOrigin(node, context, modules, classify) {
  const container = arrayContainer(node, context);
  if (!container) return null;
  if (container.variables.some((v) => arrayPropertyBlocked(v, [], context))) return unknown();
  return elementOrigin(container.array, context, modules, new Set(), classify);
}

module.exports = {
  arrayElementOrigin,
  bindingPattern,
  elementOrigin,
  iterableWritten,
  loopElementOrigin,
  nestedObjectPatterns,
  patternSegment,
};
