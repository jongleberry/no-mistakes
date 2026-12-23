"use strict";

const { isTransparentExpression, unwrapExpression, unwrapSequence } = require("./async-ast");
const { memberPropertyName, resolveVariable } = require("./async-target-bindings");
const { literalString } = require("./logical-call");
const { resultDiscarded } = require("./restricted-api-usage-discard");
const { isReference, isTypePosition, isWriteTarget } = require("./restricted-api-usage-positions");
const { importEqualsBinding, requireCallSource } = require("./restricted-api-usage-sources");

function namespaceBinding(
  expression,
  context,
  bindings,
  { includeTypeImports = false, allowTypeOnly = false, foldConstants = false } = {},
  seen = new Set(),
) {
  const object = unwrapSequence(expression);
  if (!object) return null;
  const required = requireCallSource(object, context, foldConstants);
  if (required) return { source: required, name: null, typeOnly: false };
  if (object.type !== "Identifier") return null;
  const variable = resolveVariable(object, context);
  if (!variable || seen.has(variable)) return null;
  const known = bindings.get(variable);
  if (known?.name === null) {
    if (known.typeOnly && (!allowTypeOnly || !includeTypeImports)) return null;
    return known;
  }
  const def = variable.defs.length === 1 ? variable.defs[0] : null;
  const equals = importEqualsBinding(def?.node, includeTypeImports);
  if (equals && (allowTypeOnly || !equals.typeOnly)) return equals;
  if (
    def?.type === "Variable" &&
    def.parent?.kind === "const" &&
    def.node?.id?.type === "Identifier"
  ) {
    seen.add(variable);
    return namespaceBinding(
      def.node.init,
      context,
      bindings,
      { includeTypeImports, allowTypeOnly, foldConstants },
      seen,
    );
  }
  return null;
}

function matches(target, binding, name) {
  return (
    binding &&
    name !== null &&
    (!target.matchesSource || target.matchesSource(binding.source)) &&
    target.imported?.test(name)
  );
}

function patternKey(property) {
  return memberPropertyName({ property: property.key, computed: property.computed });
}

function patternLocal(property) {
  const value = property.value?.type === "AssignmentPattern" ? property.value.left : property.value;
  return value?.type === "Identifier" ? value : null;
}

function insideImportEquals(node) {
  for (let cur = node.parent; cur; cur = cur.parent) {
    if (cur.type === "TSImportEqualsDeclaration") return true;
  }
  return false;
}

function unwrapValueForwarding(node) {
  let current = node;
  for (;;) {
    const parent = current.parent;
    if (isTransparentExpression(parent)) {
      current = parent;
    } else if (parent?.type === "SequenceExpression" && parent.expressions.at(-1) === current) {
      current = parent;
    } else {
      return current;
    }
  }
}

module.exports = {
  insideImportEquals,
  matches,
  namespaceBinding,
  patternKey,
  patternLocal,
  unwrapExpression,
  unwrapValueForwarding,
  literalString,
  resultDiscarded,
  isReference,
  isTypePosition,
  isWriteTarget,
};
