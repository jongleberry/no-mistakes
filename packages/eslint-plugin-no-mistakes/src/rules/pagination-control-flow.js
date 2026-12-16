"use strict";

function containsNode(outer, node) {
  return outer !== null && outer.range[0] <= node.range[0] && node.range[1] <= outer.range[1];
}

function scopeOwner(node) {
  let current = node;
  while (current && current.type !== "Program" && !/Function/.test(current.type)) {
    current = current.parent;
  }
  return current;
}

function isLoop(node) {
  return /^(For|ForIn|ForOf|While|DoWhile)Statement$/.test(node.type);
}

function hasStatement(node, type) {
  if (!node || typeof node.type !== "string" || /Function/.test(node.type)) return false;
  if (node.type === type) return true;
  return Object.keys(node).some((key) => {
    if (key === "parent") return false;
    const value = node[key];
    return Array.isArray(value)
      ? value.some((child) => hasStatement(child, type))
      : hasStatement(value, type);
  });
}

function catchingTry(exit) {
  const owner = scopeOwner(exit);
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (node.type === "TryStatement" && node.handler !== null && containsNode(node.block, exit)) {
      return node;
    }
  }
  return null;
}

function sharedLoops(exit, target) {
  const owner = scopeOwner(exit);
  const loops = new Set();
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (isLoop(node)) loops.add(node);
  }
  let inner = null;
  let outer = null;
  for (let node = target.parent; node && node !== owner; node = node.parent) {
    if (!loops.has(node)) continue;
    if (inner === null) inner = node;
    outer = node;
  }
  return { inner, outer };
}

// A jump inside a handler can leave toward the comparison even when a later return or throw
// makes the handler look abrupt. Jump destinations are subtle inside nested loops, switches,
// and try/finally composition, so any direct jump keeps the growth rather than risking a miss.
function jumpMayReachTarget(clause) {
  return hasStatement(clause, "BreakStatement") || hasStatement(clause, "ContinueStatement");
}

module.exports = {
  catchingTry,
  containsNode,
  hasStatement,
  jumpMayReachTarget,
  scopeOwner,
  sharedLoops,
};
