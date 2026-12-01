"use strict";

const { memberName, propertyName, unwrap } = require("./test-message-expect");
const { moduleMember } = require("./test-no-wall-time-assertions-bindings");
const { literalString } = require("./module-mock-helpers");
const { immutableConstDef, relativeExport } = require("./test-no-unfailable-assertion-assertions");

const THROWING_QUERY_PATTERN = /^(?:get|find)(?:All)?By[A-Z]/;
const STANDARD_THROWING_QUERY_PATTERN =
  /^(?:get|find)(?:All)?By(?:Role|LabelText|PlaceholderText|Text|DisplayValue|AltText|Title|TestId)$/;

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

function throwingQueryCallee(callee, context, allowRelative) {
  const current = unwrap(callee);
  const direct = testingLibraryExport(current, context, allowRelative);
  const directPattern = allowRelative ? STANDARD_THROWING_QUERY_PATTERN : THROWING_QUERY_PATTERN;
  if (direct && directPattern.test(direct)) return direct;
  if (current.type === "MemberExpression") {
    const name = memberName(current);
    return name &&
      THROWING_QUERY_PATTERN.test(name) &&
      isQueryContainer(current.object, context, allowRelative)
      ? name
      : null;
  }
  if (current.type !== "Identifier") return null;
  const decl = immutableConstDef(current, context);
  if (!decl) return null;
  if (decl.id.type === "Identifier") return throwingQueryCallee(decl.init, context, allowRelative);
  if (decl.id.type === "ObjectPattern" && isQueryContainer(decl.init, context, allowRelative)) {
    const name = destructuredPropertyName(decl.id, current.name);
    return name && THROWING_QUERY_PATTERN.test(name) ? name : null;
  }
  return null;
}

function throwingQueryName(node, context, allowRelative = false) {
  let current = unwrap(node);
  if (current.type === "AwaitExpression") current = unwrap(current.argument);
  if (current.type === "CallExpression")
    return throwingQueryCallee(current.callee, context, allowRelative);
  if (current.type !== "Identifier") return null;
  const decl = immutableConstDef(current, context);
  return decl?.id.type === "Identifier"
    ? throwingQueryName(decl.init, context, allowRelative)
    : null;
}

module.exports = { throwingQueryName };
