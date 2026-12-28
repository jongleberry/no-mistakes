"use strict";

const { findContainingRoot, traverse } = require("./async-ast");
const { resolveModuleBinding } = require("./module-binding");
const { isTestCall } = require("./test-no-shared-state-callees");
const { memberName } = require("./test-message-expect");
const { TEST_MODULES } = require("./test-modules");

// A helper can contribute to a caller's count outside its lexical owners.
// Keep its assertion whenever the file uses the binding, including as an alias.
function usedAsHelper(owner, context) {
  if (owner.type === "Program") return false;
  const binding = owner.type === "FunctionDeclaration" ? owner : owner.parent;
  if (binding.type !== "FunctionDeclaration" && binding.type !== "VariableDeclarator") {
    // Unknown calls can store or return a callback. Only inherit the lexical
    // count for test bodies and iteration or retry callbacks.
    if (binding.type !== "CallExpression") return true;
    if (isTestCall(binding) || memberName(binding.callee) === "forEach") return false;
    const target = resolveModuleBinding(binding.callee, context);
    if (TEST_MODULES.has(target?.source) && ["it", "test"].includes(target.exported)) return false;
    return !(target?.exported === "waitFor" && target.source.startsWith("@testing-library/"));
  }
  // Direct exports need no local read. Export specifiers already count as reads.
  const declaration = binding.type === "VariableDeclarator" ? binding.parent : binding;
  if (["ExportNamedDeclaration", "ExportDefaultDeclaration"].includes(declaration.parent.type)) {
    return true;
  }
  return context.sourceCode
    .getDeclaredVariables(binding)
    .some(
      (variable) =>
        variable.name === binding.id?.name && variable.references.some((ref) => ref.isRead()),
    );
}

// Dropping an expect inside a callback can break the enclosing test's count.
// Scan each lexical owner once, keeping unrelated tests independent.
function hasAssertionCountCheck(node, context, cache) {
  const counts = (cache.counts ??= new WeakMap());
  for (let owner = findContainingRoot(node); owner; owner = findContainingRoot(owner)) {
    if (!counts.has(owner)) {
      let found = usedAsHelper(owner, context);
      traverse(context, owner, (child) => {
        if (child.type !== "CallExpression") return;
        const name = memberName(child.callee);
        if (name === "assertions" || name === "hasAssertions") found = true;
      });
      counts.set(owner, found);
    }
    if (counts.get(owner)) return true;
    if (owner.type === "Program") break;
  }
  return false;
}

module.exports = { hasAssertionCountCheck };
