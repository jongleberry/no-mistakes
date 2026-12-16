"use strict";

const { alwaysExits } = require("./test-no-delayed-rejects-abrupt");
const { thrownCompletionCanReachMatcher } = require("./test-no-delayed-rejects-transfers");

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
  for (let node = exit.parent; node; node = node.parent) {
    if (node.type === "TryStatement" && node.handler !== null && containsNode(node.block, exit)) {
      return node;
    }
  }
  return null;
}

function innermostSharedLoop(exit, target) {
  const owner = scopeOwner(exit);
  const loops = new Set();
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (isLoop(node)) loops.add(node);
  }
  for (let node = target.parent; node && node !== owner; node = node.parent) {
    if (loops.has(node)) return node;
  }
  return null;
}

// A jump inside a handler can leave toward the comparison even when a later return or throw
// makes the handler look abrupt. Jump destinations are subtle inside nested loops, switches,
// and try/finally composition, so any direct jump keeps the growth rather than risking a miss.
function jumpMayReachTarget(clause) {
  return hasStatement(clause, "BreakStatement") || hasStatement(clause, "ContinueStatement");
}

// A break, continue, or throw in a finalizer can override a pending return or throw. Where
// that completion lands is control-flow dependent, so keep the growth unless no finalizer can
// interrupt the exit.
function finalizerMayOverrideExit(exit) {
  for (let node = exit.parent; node; node = node.parent) {
    if (
      node.type === "TryStatement" &&
      node.finalizer !== null &&
      (containsNode(node.block, exit) || containsNode(node.handler, exit)) &&
      (jumpMayReachTarget(node.finalizer) || hasStatement(node.finalizer, "ThrowStatement"))
    ) {
      return true;
    }
  }
  return false;
}

function catchMayRepeatLoop(exit, target) {
  const caught = catchingTry(exit);
  if (caught === null) return false;
  const loop = innermostSharedLoop(exit, target);
  if (loop === null || !containsNode(loop, caught.handler)) return false;
  return !alwaysExits(caught.handler.body) || jumpMayReachTarget(caught.handler.body);
}

function controlJumpMayReachTarget(exit) {
  for (let node = exit.parent; node; node = node.parent) {
    if (node.type !== "TryStatement") continue;
    if (
      node.handler !== null &&
      containsNode(node.block, exit) &&
      jumpMayReachTarget(node.handler.body)
    ) {
      return true;
    }
    if (node.finalizer !== null && jumpMayReachTarget(node.finalizer)) return true;
  }
  return false;
}

// The shared throw analysis covers ordinary catch and finally control flow. Loop re-entry
// and break or continue destinations need the two conservative checks above before a throw
// can be treated as proof that the comparison is unreachable.
function throwCanReachTarget(exit, target) {
  return (
    thrownCompletionCanReachMatcher(exit, target) ||
    catchMayRepeatLoop(exit, target) ||
    controlJumpMayReachTarget(exit)
  );
}

module.exports = {
  containsNode,
  finalizerMayOverrideExit,
  scopeOwner,
  throwCanReachTarget,
};
