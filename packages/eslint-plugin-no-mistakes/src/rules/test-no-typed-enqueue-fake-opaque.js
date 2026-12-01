"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  isReassigned,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { requireResolution } = require("./async-target-sources");
const { memberPropertyName } = require("./logical-call");
const {
  frameworkModules,
  patternExportName,
  referenceBinding,
  scopeContext,
} = require("./test-no-typed-enqueue-fake-helpers");

function stableLetLoad(node, context) {
  const seen = new Set();
  let target = unwrapExpression(node);
  while (target?.type === "Identifier") {
    const initializer = stableConstInitializer(target, context, seen);
    if (!initializer) break;
    target = unwrapExpression(initializer);
  }
  if (target?.type !== "Identifier" || isReassigned(target, context)) return false;
  const variable = resolveVariable(target, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable" || def.parent?.kind === "const") return false;
  return requireResolution(def.node?.init, context)?.source === null;
}

function isNestedTarget(node, context) {
  const seen = new Set();
  let target = node;
  while (target?.type === "Identifier") {
    const variable = resolveVariable(target, context);
    if (!variable || seen.has(variable)) return false;
    seen.add(variable);
    const def = variable.defs.length === 1 ? variable.defs[0] : null;
    if (def?.type !== "Variable") return false;
    if (def.node.id.type !== "Identifier") {
      const pattern = def.node.id;
      const restNamespace =
        pattern.type === "ObjectPattern" &&
        pattern.properties.some(
          (property) =>
            property.type === "RestElement" &&
            property.argument.type === "Identifier" &&
            property.argument.name === target.name,
        );
      return (
        def.parent?.kind !== "const" ||
        (!restNamespace && patternExportName(pattern, target.name) !== "default")
      );
    }
    if (def.parent?.kind !== "const") return false;
    target = unwrapExpression(def.node.init);
  }
  return false;
}

function isUnsupportedMember(expr) {
  if (expr?.type !== "MemberExpression") return false;
  if (expr.computed) return true;
  const owner = unwrapExpression(expr.object);
  return (
    owner?.type === "MemberExpression" &&
    (owner.computed ||
      memberPropertyName(owner) !== "default" ||
      unwrapExpression(owner.object)?.type === "MemberExpression")
  );
}

function unresolvedRequire(node, context) {
  node = unwrapExpression(node);
  const resolved = requireResolution(node, context);
  if (resolved) return resolved.source === null;
  if (node?.type !== "Identifier") return false;
  const binding = referenceBinding(node, context.sourceCode);
  const variable = binding?.defs.length === 1 ? binding.defs[0] : null;
  if (
    variable?.type !== "Variable" ||
    variable.node?.id?.type !== "Identifier" ||
    isReassigned(node, context)
  ) {
    return false;
  }
  return requireResolution(variable.node.init, context)?.source === null;
}

function opaqueFrameworkReceiver(receiver, sourceCode) {
  receiver = unwrapExpression(receiver);
  const context = scopeContext(sourceCode);
  if (receiver?.type === "MemberExpression") {
    return (
      frameworkModules.has(memberPropertyName(receiver)) &&
      unresolvedRequire(unwrapExpression(receiver.object), context)
    );
  }
  if (receiver?.type !== "Identifier") return false;
  const binding = referenceBinding(receiver, sourceCode);
  const variable = binding?.defs.length === 1 ? binding.defs[0] : null;
  if (variable?.type !== "Variable" || isReassigned(receiver, context)) {
    return false;
  }
  if (variable.node.id?.type === "Identifier") {
    const init = unwrapExpression(variable.node.init);
    return (
      init?.type === "MemberExpression" &&
      !init.computed &&
      opaqueFrameworkReceiver(init, sourceCode)
    );
  }
  if (variable.node.id?.type !== "ObjectPattern") return false;
  return (
    frameworkModules.has(patternExportName(variable.node.id, receiver.name)) &&
    unresolvedRequire(variable.node.init, context)
  );
}

module.exports = { isNestedTarget, isUnsupportedMember, opaqueFrameworkReceiver, stableLetLoad };
