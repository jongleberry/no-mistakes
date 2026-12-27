"use strict";

const { findContainingRoot, traverse } = require("./async-ast");
const { memberName } = require("./test-message-expect");

// A helper can contribute to a caller's count outside its lexical owners.
// Keep its assertion whenever the file uses the binding, including as an alias.
function usedAsHelper(owner, sourceCode) {
  const binding = owner.type === "FunctionDeclaration" ? owner : owner.parent;
  if (binding?.type !== "FunctionDeclaration" && binding?.type !== "VariableDeclarator") {
    return binding?.type === "Property" || binding?.type === "MethodDefinition";
  }
  return sourceCode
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
      let found = usedAsHelper(owner, context.sourceCode);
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
