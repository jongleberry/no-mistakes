"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { literalString } = require("./ast-property-name");
const { stableVariable } = require("./async-target-bindings");

const SDK = "sdk";
const OTHER = "other";
const UNKNOWN = "unknown";
const MAX_DEPTH = 8;

function sdk(segments = []) {
  return { status: SDK, segments };
}

function other() {
  return { status: OTHER, segments: [] };
}

function unknown() {
  return { status: UNKNOWN, segments: [] };
}

function stablePropertyValue(node, context) {
  const variable = stableVariable(node, context);
  return variable ? unwrapExpression(variable.defs[0].node.init) : null;
}

function literalPropertyName(property) {
  const literal = literalString(property);
  if (literal != null) return literal;
  if (
    property?.type === "Literal" &&
    (typeof property.value === "number" ||
      typeof property.value === "boolean" ||
      typeof property.value === "bigint")
  ) {
    return String(property.value);
  }
  return null;
}

function computedName(node, context, includeNumericBinding = false) {
  const property = unwrapSequence(unwrapExpression(node));
  if (property?.type === "Identifier") {
    const value = stablePropertyValue(property, context);
    return includeNumericBinding ? literalPropertyName(value) : literalString(value);
  }
  return literalPropertyName(property);
}

function declarationKey(prop, context) {
  if (prop.computed) return computedName(prop.key, context) ?? undefined;
  const key = prop.key;
  if (key.type === "Identifier") return key.name;
  if (
    key.type === "Literal" &&
    (typeof key.value === "string" ||
      typeof key.value === "number" ||
      typeof key.value === "boolean" ||
      typeof key.value === "bigint")
  ) {
    return String(key.value);
  }
  return undefined;
}

function segmentName(member, context) {
  if (!member.computed) {
    if (member.property?.type === "PrivateIdentifier") return `#${member.property.name}`;
    return member.property.name;
  }
  return computedName(member.property, context, true);
}

function pathOf(node, context, includeCalls) {
  let current = unwrapSequence(unwrapExpression(node));
  const segments = [];
  // Only a trailing call (`client.chat.completions.create()`) belongs to the
  // path. `client.chat().completions` reads the call result, so stop there.
  let peelCalls = includeCalls;
  while (current && segments.length < 32) {
    if (current.type === "MemberExpression") {
      segments.unshift(segmentName(current, context));
      current = unwrapSequence(unwrapExpression(current.object));
      peelCalls = false;
      continue;
    }
    const callee = unwrapExpression(current.callee);
    if (
      peelCalls &&
      (current.type === "CallExpression" || current.type === "NewExpression") &&
      callee?.type === "MemberExpression"
    ) {
      current = callee;
      continue;
    }
    break;
  }
  return { root: current, segments };
}

function moduleDefault(def) {
  const fallback = def.name?.parent;
  if (def.node?.id?.type !== "ObjectPattern" || fallback?.type !== "AssignmentPattern") return null;
  return fallback.left === def.name ? fallback.right : null;
}

function moduleOrigin(fact, modules) {
  if (!fact?.source) return unknown();
  if (!modules.has(fact.source)) return other();
  if (fact.status !== "export" && fact.status !== "namespace") return unknown();
  // A named export is that member. The default export is the client root.
  if (fact.status === "export" && fact.exported && fact.exported !== "default") {
    return sdk([fact.exported]);
  }
  return sdk();
}

function importOrigin(node, modules) {
  const source = literalString(unwrapExpression(node.source));
  if (!source) return unknown();
  return modules.has(source) ? sdk() : other();
}

function sameSegments(left, right) {
  return (
    left.segments.length === right.segments.length &&
    left.segments.every((segment, index) => segment === right.segments[index])
  );
}

function merge(left, right) {
  if (left.status === OTHER && right.status === OTHER) return other();
  if (left.status === SDK && right.status === SDK && sameSegments(left, right)) return left;
  return unknown();
}

function readEvidence(branch) {
  return branch.status === SDK ? [branch.segments] : (branch.evidence ?? []);
}

function combineReadBranches(left, right, segments, blocked) {
  const origin = right ? merge(left, right) : left;
  if (!blocked && (!right || origin.status !== UNKNOWN)) return origin;
  const evidence = right ? [left, right].flatMap(readEvidence) : readEvidence(left);
  return { status: UNKNOWN, segments, evidence, hitDepth: left.hitDepth || right?.hitDepth };
}

const originCaches = new WeakMap();

function originCache(modules) {
  let cache = originCaches.get(modules);
  if (!cache) {
    cache = new WeakMap();
    originCaches.set(modules, cache);
  }
  return cache;
}

function leaf(origin, cyclic = false, hitDepth = false) {
  return { origin, hops: 0, cyclic, hitDepth };
}

function step(res, count = 1) {
  return { origin: res.origin, hops: res.hops + count, cyclic: res.cyclic, hitDepth: res.hitDepth };
}

function combineTraces(left, right) {
  return {
    origin: merge(left.origin, right.origin),
    hops: Math.max(left.hops, right.hops),
    cyclic: left.cyclic || right.cyclic,
    hitDepth: left.hitDepth || right.hitDepth,
  };
}

function memoized(modules, key, depth, maxDepth, compute) {
  const cache = originCache(modules);
  const entry = cache.get(key);
  if (entry) {
    if (!entry.hitDepth && depth + entry.hops <= maxDepth) {
      return { origin: entry.origin, hops: entry.hops, cyclic: false, hitDepth: false };
    }
    if (entry.hitDepth && depth >= entry.atDepth) {
      return { origin: unknown(), hops: 0, cyclic: false, hitDepth: true };
    }
  }
  const res = compute();
  if (!res.cyclic) {
    if (!res.hitDepth) {
      cache.set(key, { origin: res.origin, hops: res.hops, hitDepth: false });
    } else if (!entry || depth < entry.atDepth) {
      cache.set(key, { hitDepth: true, atDepth: depth });
    }
  }
  return res;
}

module.exports = {
  SDK,
  OTHER,
  UNKNOWN,
  MAX_DEPTH,
  sdk,
  other,
  unknown,
  computedName,
  declarationKey,
  segmentName,
  pathOf,
  moduleDefault,
  moduleOrigin,
  importOrigin,
  merge,
  combineReadBranches,
  leaf,
  step,
  combineTraces,
  memoized,
};
