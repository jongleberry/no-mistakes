"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./ast-property-name");

const SDK = "sdk";
const OTHER = "other";
const UNKNOWN = "unknown";

function sdk(segments = []) {
  return { status: SDK, segments };
}

function other() {
  return { status: OTHER, segments: [] };
}

function unknown() {
  return { status: UNKNOWN, segments: [] };
}

function isLocalSpecifier(source) {
  return (
    source.startsWith(".") ||
    source.startsWith("/") ||
    source.startsWith("\\") ||
    source.startsWith("#") ||
    source.startsWith("file:")
  );
}

function constString(node, context) {
  const current = unwrapExpression(node);
  if (current?.type !== "Identifier") return null;
  const variable = resolveVariable(current, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(current, context)) return null;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  return literalString(def.node.init);
}

function segmentName(member, context) {
  if (!member.computed) {
    if (member.property?.type === "PrivateIdentifier") return `#${member.property.name}`;
    return member.property.name;
  }
  const property = unwrapExpression(member.property);
  const literal = literalString(property);
  if (literal != null) return literal;
  if (
    property?.type === "Literal" &&
    (typeof property.value === "number" || typeof property.value === "boolean")
  ) {
    return String(property.value);
  }
  if (property?.type === "Identifier") {
    const resolved = constString(property, context);
    return resolved == null ? null : resolved;
  }
  return null;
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

function moduleOrigin(fact, modules) {
  if (
    !fact ||
    fact.status === "opaque" ||
    (fact.status !== "export" && fact.status !== "namespace")
  ) {
    return unknown();
  }
  if (!fact.source || isLocalSpecifier(fact.source)) return unknown();
  if (!modules.has(fact.source)) return other();
  // A named export is that member. The default export is the client root.
  if (fact.status === "export" && fact.exported && fact.exported !== "default") {
    return sdk([fact.exported]);
  }
  return sdk();
}

function importOrigin(node, modules) {
  const source = literalString(unwrapExpression(node.source));
  if (!source || isLocalSpecifier(source)) return unknown();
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

module.exports = {
  SDK,
  OTHER,
  UNKNOWN,
  sdk,
  other,
  unknown,
  constString,
  segmentName,
  pathOf,
  moduleOrigin,
  importOrigin,
  merge,
};
