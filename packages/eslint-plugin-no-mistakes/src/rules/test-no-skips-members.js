"use strict";

const { stableConstInitializer } = require("./async-target-bindings");
const { requireResolution } = require("./async-target-sources");
const { isUnresolved, moduleLoad } = require("./module-load");
const { literalString } = require("./module-mock-helpers");
const { unwrapExpression } = require("./async-ast");

// extend is a transparent Playwright/Vitest fixture wrapper, including chained .extend().
const RUNNER_CHAIN = new Set(
  "skip skipIf runIf only todo fixme each for concurrent sequential fails fail serial parallel describe extend".split(
    " ",
  ),
);

function immutableKey(node, context) {
  const seen = new Set();
  while (node) {
    node = unwrapExpression(node);
    const literal = literalString(node);
    if (literal !== null) return literal;
    node = stableConstInitializer(node, context, seen);
  }
  return null;
}

function memberName(node, context) {
  if (!node.computed && node.property.type === "Identifier") return node.property.name;
  return immutableKey(node.property, context);
}

function unwrapBinding(node) {
  let current = node;
  while (current.type === "AssignmentPattern") current = current.left;
  return current;
}

function propertyKey(property) {
  if (!property.computed && property.key.type === "Identifier") return property.key.name;
  return literalString(property.key);
}

function patternBindingName(pattern, name, directOnly = false) {
  for (const property of pattern.properties) {
    if (property.type !== "Property") continue;
    const value = unwrapBinding(property.value);
    if (value.type === "Identifier" && value.name === name) return propertyKey(property);
    if (!directOnly && value.type === "ObjectPattern") {
      const nested = patternBindingName(value, name);
      if (nested) return nested;
    }
  }
  return null;
}

// `const check = require("vitest").test` is the named export, not the module.
function requireExport(init, context) {
  if (init?.type !== "MemberExpression" || init.computed) return null;
  const name = memberName(init, context);
  if (!name) return null;
  const required = requireResolution(unwrapExpression(init.object), context);
  return required ? { source: required.source, name } : null;
}

function requireMemberBinding(object, name, context, admit, testModules) {
  if (!name) return null;
  const required = requireResolution(unwrapExpression(object), context);
  if (!required?.source) return null;
  const admitted = admit(required.source, name, false, testModules);
  return admitted?.framework ? admitted : null;
}

function unresolvedRunner(node, context, seen = new Set()) {
  const root = unwrapExpression(node);
  if (root?.type === "CallExpression") {
    const callee = unwrapExpression(root.callee);
    if (
      callee?.type === "MemberExpression" &&
      ["extend", "runIf", "skipIf"].includes(memberName(callee, context))
    ) {
      return unresolvedRunner(callee.object, context, seen);
    }
  }
  if (root?.type === "Identifier") {
    const init = stableConstInitializer(root, context, seen);
    if (init && unresolvedRunner(init, context, seen)) return true;
  }
  if (root?.type === "MemberExpression") {
    if (root.computed || moduleLoad(root.object, context)?.source != null) return false;
    if (RUNNER_CHAIN.has(memberName(root, context)))
      return unresolvedRunner(root.object, context, seen);
  }
  return isUnresolved(moduleLoad(root, context));
}

module.exports = {
  memberName,
  patternBindingName,
  requireExport,
  requireMemberBinding,
  unresolvedRunner,
  RUNNER_CHAIN,
};
