"use strict";

const { memberName, propertyName, unwrap } = require("./test-message-expect");
const { moduleMember } = require("./test-no-wall-time-assertions-bindings");
const { literalString } = require("./module-mock-helpers");
const { immutableConstDef, relativeExport } = require("./test-no-unfailable-assertion-assertions");
const {
  hasOptionalChainInReceiver,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");

const THROWING_QUERY_PATTERN = /^(?:get|find)(?:All)?By[A-Z]/;
const STANDARD_THROWING_QUERY_PATTERN =
  /^(?:get|find)(?:All)?By(?:Role|LabelText|PlaceholderText|Text|DisplayValue|AltText|Title|TestId)$/;
const NULL_RETURNING_QUERY_PATTERN = /^query(?:All)?By[A-Z]/;
const DOM_NULL_RETURNING_METHODS = new Set([
  "querySelector",
  "querySelectorAll",
  "getElementById",
  "getElementsByClassName",
  "getElementsByTagName",
  "getElementsByName",
]);

function testingLibraryExport(node, context, allowRelative) {
  if (allowRelative) return relativeExport(node, context);
  const member = moduleMember(unwrap(node), context);
  return member && member.source.startsWith("@testing-library/") ? member.name : null;
}

function isQueryContainer(node, context, allowRelative) {
  let current = unwrap(node);
  if (current.type === "AwaitExpression") current = unwrap(current.argument);
  if (testingLibraryExport(current, context, allowRelative) === "screen") return true;
  if (current.type === "CallExpression") {
    const name = testingLibraryExport(current.callee, context, allowRelative);
    return allowRelative ? Boolean(name) : name === "render" || name === "within";
  }
  if (current.type !== "Identifier") return false;
  const decl = immutableConstDef(current, context);
  return decl?.id.type === "Identifier" && isQueryContainer(decl.init, context, allowRelative);
}

function destructuredPropertyName(pattern, localName) {
  for (const prop of pattern.properties) {
    if (prop.type !== "Property") continue;
    let target = prop.value;
    while (target.type === "AssignmentPattern") target = target.left;
    if (target.type === "Identifier" && target.name === localName) {
      return prop.computed ? literalString(prop.key) : propertyName(prop.key);
    }
  }
  return null;
}

function matchingQueryCallee(callee, directPattern, memberPattern, context, allowRelative) {
  const current = unwrap(callee);
  const direct = testingLibraryExport(current, context, allowRelative);
  if (direct && directPattern.test(direct)) return direct;
  if (current.type === "MemberExpression") {
    const name = memberName(current);
    return name &&
      memberPattern.test(name) &&
      isQueryContainer(current.object, context, allowRelative)
      ? name
      : null;
  }
  if (current.type !== "Identifier") return null;
  const decl = immutableConstDef(current, context);
  if (!decl) return null;
  if (decl.id.type === "Identifier") {
    return matchingQueryCallee(decl.init, directPattern, memberPattern, context, allowRelative);
  }
  if (decl.id.type === "ObjectPattern" && isQueryContainer(decl.init, context, allowRelative)) {
    const name = destructuredPropertyName(decl.id, current.name);
    return name && memberPattern.test(name) ? name : null;
  }
  return null;
}

function throwingQueryName(node, context, allowRelative = false) {
  let current = unwrap(node);
  if (current.type === "AwaitExpression") current = unwrap(current.argument);
  if (current.type === "CallExpression") {
    const directPattern = allowRelative ? STANDARD_THROWING_QUERY_PATTERN : THROWING_QUERY_PATTERN;
    return matchingQueryCallee(
      current.callee,
      directPattern,
      THROWING_QUERY_PATTERN,
      context,
      allowRelative,
    );
  }
  if (current.type !== "Identifier") return null;
  const decl = immutableConstDef(current, context);
  return decl?.id.type === "Identifier"
    ? throwingQueryName(decl.init, context, allowRelative)
    : null;
}

function isDefaultRenderCall(node, context, allowRelative) {
  const current = unwrapNoChain(node);
  if (current?.type !== "CallExpression") return false;
  const name = testingLibraryExport(current.callee, context, allowRelative);
  if (allowRelative ? !name || !/^render/i.test(name) : name !== "render") return false;
  if (current.arguments.length <= 1) return true;
  const opts = unwrapNoChain(current.arguments[1]);
  if (opts?.type !== "ObjectExpression") return false;
  return opts.properties.every((prop) => {
    if (prop.type !== "Property") return false;
    const key = prop.computed ? literalString(prop.key) : propertyName(prop.key);
    return Boolean(key) && key !== "container";
  });
}

function isRenderResult(node, context, allowRelative, seen = new Set()) {
  const current = unwrapNoChain(node);
  if (isDefaultRenderCall(current, context, allowRelative)) return true;
  if (current?.type !== "Identifier" || seen.has(current.name)) return false;
  const decl = immutableConstDef(current, context);
  if (decl?.id.type !== "Identifier") return false;
  seen.add(current.name);
  return isRenderResult(decl.init, context, allowRelative, seen);
}

function isRenderContainer(node, context, allowRelative = false, seen = new Set()) {
  const current = unwrapNoChain(node);
  if (
    current?.type === "MemberExpression" &&
    !hasOptionalChainInReceiver(current) &&
    memberName(current) === "container"
  ) {
    return isRenderResult(current.object, context, allowRelative);
  }
  if (current?.type !== "Identifier" || seen.has(current.name)) return false;
  const decl = immutableConstDef(current, context);
  if (!decl) return false;
  if (decl.id.type === "Identifier") {
    seen.add(current.name);
    return isRenderContainer(decl.init, context, allowRelative, seen);
  }
  if (decl.id.type === "ObjectPattern") {
    return (
      destructuredPropertyName(decl.id, current.name) === "container" &&
      isRenderResult(decl.init, context, allowRelative)
    );
  }
  return false;
}

function nullReturningQueryName(node, context) {
  const current = resolveConstNoChain(node, context);
  if (current?.type !== "CallExpression" || hasOptionalChainInReceiver(current)) return null;
  const callee = unwrapNoChain(current.callee);
  if (callee?.type === "MemberExpression") {
    const name = memberName(callee);
    if (name && DOM_NULL_RETURNING_METHODS.has(name)) return name;
  }
  return matchingQueryCallee(
    callee,
    NULL_RETURNING_QUERY_PATTERN,
    NULL_RETURNING_QUERY_PATTERN,
    context,
    false,
  );
}

module.exports = { isRenderContainer, nullReturningQueryName, throwingQueryName };
