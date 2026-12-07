"use strict";

const { memberName, propertyName, unwrap } = require("./test-message-expect");
const { moduleMember } = require("./test-no-wall-time-assertions-bindings");
const { literalString } = require("./module-mock-helpers");
const { immutableConstDef, relativeExport } = require("./test-no-unfailable-assertion-assertions");
const {
  hasObjectOptionExcluding,
  hasOptionalChainInReceiver,
  resolveConstNoChain,
  unwrapNoChain,
} = require("./test-no-unfailable-assertion-ast");

const THROWING_QUERY_PATTERN = /^(?:get|find)(?:All)?By[A-Z]/;
const STANDARD_THROWING_QUERY_PATTERN =
  /^(?:get|find)(?:All)?By(?:Role|LabelText|PlaceholderText|Text|DisplayValue|AltText|Title|TestId)$/;
const STANDARD_NULL_QUERY_PATTERN =
  /^query(?:All)?By(?:Role|LabelText|PlaceholderText|Text|DisplayValue|AltText|Title|TestId)$/;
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

function isQueryContainer(node, context, allowRelative, defaultQueriesOnly = false) {
  let current = unwrap(node);
  if (current.type === "AwaitExpression") current = unwrap(current.argument);
  if (testingLibraryExport(current, context, allowRelative) === "screen") return true;
  if (current.type === "CallExpression") {
    const name = testingLibraryExport(current.callee, context, allowRelative);
    if (defaultQueriesOnly) {
      if (name === "within") {
        return (
          !current.arguments.some((arg) => arg.type === "SpreadElement") &&
          current.arguments.length <= 1
        );
      }
      return name === "render" && hasObjectOptionExcluding(current, new Set(["queries"]));
    }
    return allowRelative ? Boolean(name) : name === "render" || name === "within";
  }
  if (current.type !== "Identifier") return false;
  const decl = immutableConstDef(current, context);
  return (
    decl?.id.type === "Identifier" &&
    isQueryContainer(decl.init, context, allowRelative, defaultQueriesOnly)
  );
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

function matchingQueryCallee(
  callee,
  directPattern,
  memberPattern,
  context,
  allowRelative,
  defaultOnly = false,
) {
  const current = unwrap(callee);
  const direct = testingLibraryExport(current, context, allowRelative);
  if (direct && directPattern.test(direct)) return direct;
  if (current.type === "MemberExpression") {
    const name = memberName(current);
    return name &&
      memberPattern.test(name) &&
      isQueryContainer(current.object, context, allowRelative, defaultOnly)
      ? name
      : null;
  }
  if (current.type !== "Identifier") return null;
  const decl = immutableConstDef(current, context);
  if (!decl) return null;
  if (decl.id.type === "Identifier") {
    return matchingQueryCallee(
      decl.init,
      directPattern,
      memberPattern,
      context,
      allowRelative,
      defaultOnly,
    );
  }
  if (
    decl.id.type === "ObjectPattern" &&
    isQueryContainer(decl.init, context, allowRelative, defaultOnly)
  ) {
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

function isRenderResult(node, context, seen = new Set()) {
  const current = unwrapNoChain(node);
  if (
    current?.type === "CallExpression" &&
    testingLibraryExport(current.callee, context, false) === "render" &&
    hasObjectOptionExcluding(current, new Set(["container", "baseElement"]))
  ) {
    return true;
  }
  if (current?.type !== "Identifier" || seen.has(current.name)) return false;
  const decl = immutableConstDef(current, context);
  if (decl?.id.type !== "Identifier") return false;
  seen.add(current.name);
  return isRenderResult(decl.init, context, seen);
}

function isRenderContainer(node, context, seen = new Set()) {
  const current = unwrapNoChain(node);
  if (
    current?.type === "MemberExpression" &&
    !hasOptionalChainInReceiver(current) &&
    memberName(current) === "container"
  ) {
    return isRenderResult(current.object, context);
  }
  if (current?.type !== "Identifier" || seen.has(current.name)) return false;
  const decl = immutableConstDef(current, context);
  if (!decl) return false;
  if (decl.id.type === "Identifier") {
    seen.add(current.name);
    return isRenderContainer(decl.init, context, seen);
  }
  if (decl.id.type === "ObjectPattern") {
    return (
      destructuredPropertyName(decl.id, current.name) === "container" &&
      isRenderResult(decl.init, context)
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
    if (
      name &&
      DOM_NULL_RETURNING_METHODS.has(name) &&
      resolveConstNoChain(callee.object, context)?.type !== "ObjectExpression"
    ) {
      return name;
    }
  }
  return matchingQueryCallee(
    callee,
    STANDARD_NULL_QUERY_PATTERN,
    STANDARD_NULL_QUERY_PATTERN,
    context,
    false,
    true,
  );
}

function isUnanalyzableQueryOrContainer(assertion, query, queryMatcher, containerMatcher, context) {
  if (
    queryMatcher &&
    ((!assertion.knownExpect && query) || throwingQueryName(assertion.actual, context, true))
  ) {
    return true;
  }
  return Boolean(
    !assertion.asyncModifier &&
    containerMatcher &&
    ((!assertion.knownExpect && isRenderContainer(assertion.actual, context, false)) ||
      isRenderContainer(assertion.actual, context, true)),
  );
}

module.exports = {
  isRenderContainer,
  isUnanalyzableQueryOrContainer,
  nullReturningQueryName,
  throwingQueryName,
};
