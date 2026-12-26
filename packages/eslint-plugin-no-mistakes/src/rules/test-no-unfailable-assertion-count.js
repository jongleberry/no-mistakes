"use strict";

const { findContainingRoot, traverse } = require("./async-ast");
const { memberName } = require("./test-message-expect");

// Dropping an expect inside a callback can break the enclosing test's count.
// Scan each lexical owner once, keeping unrelated tests independent.
function hasAssertionCountCheck(node, context, cache) {
  const counts = (cache.counts ??= new WeakMap());
  for (let owner = findContainingRoot(node); owner; owner = findContainingRoot(owner)) {
    if (!counts.has(owner)) {
      let found = false;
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
