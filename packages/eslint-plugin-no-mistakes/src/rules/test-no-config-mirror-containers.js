"use strict";

const { unwrapExpression } = require("./async-ast");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { isUnshadowedGlobal } = require("./test-no-fixed-temp-paths-bindings");

function hasOtherContainerUses(input, context, array = false, allowedUse) {
  const node = unwrapExpression(input);
  if (node?.type !== "Identifier") return false;
  const binding = resolveVariable(node, context);
  return binding?.references.some(
    ({ init, identifier }) =>
      !init &&
      identifier !== node &&
      !allowedUse?.(identifier) &&
      !(
        array &&
        identifier.parent?.type === "SpreadElement" &&
        identifier.parent.parent?.type === "ArrayExpression"
      ),
  );
}

function hasSharedUrlInput(input, context, resolve, allowedUse) {
  const seen = new Set();
  function visit(node) {
    let current = unwrapExpression(node);
    let shared = false;
    while (current?.type === "Identifier") {
      const initializer = stableConstInitializer(current, context, seen);
      if (!initializer) return false;
      shared ||= hasOtherContainerUses(current, context, false, allowedUse);
      current = unwrapExpression(initializer);
    }
    if (current?.type === "NewExpression") {
      return shared && isUnshadowedGlobal(unwrapExpression(current.callee), "URL", context);
    }
    if (current?.type !== "CallExpression" || !resolve) return false;
    const binding = resolve(current.callee);
    if (binding === "url.fileURLToPath") return visit(current.arguments[0]);
    return (
      typeof binding === "string" && binding.startsWith("path.") && current.arguments.some(visit)
    );
  }
  return visit(input);
}

module.exports = { hasOtherContainerUses, hasSharedUrlInput };
