"use strict";

const { thrownCompletionCanReachMatcher } = require("./test-no-delayed-rejects-transfers");
const { catchMayRepeatLoop, continuationExitPrevents } = require("./pagination-catch-continuation");
const {
  catchingTry,
  containsNode,
  hasStatement,
  jumpMayReachTarget,
  scopeOwner,
} = require("./pagination-control-flow");

// A break, continue, or throw in a finalizer can override a pending return or throw. Where
// that completion lands is control-flow dependent, so keep the growth unless no finalizer can
// interrupt the exit.
function finalizerMayOverrideExit(exit) {
  const owner = scopeOwner(exit);
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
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

function controlJumpMayReachTarget(exit) {
  const owner = scopeOwner(exit);
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (node.type !== "TryStatement") continue;
    if (
      node.handler !== null &&
      containsNode(node.block, exit) &&
      jumpMayReachTarget(node.handler.body)
    ) {
      return true;
    }
    if (
      node.finalizer !== null &&
      !containsNode(node.finalizer, exit) &&
      jumpMayReachTarget(node.finalizer)
    ) {
      return true;
    }
  }
  return false;
}

// The shared throw analysis covers ordinary catch and finally control flow. Loop re-entry
// and break or continue destinations need the two conservative checks above before a throw
// can be treated as proof that the comparison is unreachable.
function throwCanReachTarget(exit, target) {
  const caught = catchingTry(exit);
  const continuationBlocked = caught !== null && continuationExitPrevents(caught, [], target);
  return (
    (thrownCompletionCanReachMatcher(exit, target, scopeOwner(exit)) && !continuationBlocked) ||
    catchMayRepeatLoop(exit, target) ||
    controlJumpMayReachTarget(exit)
  );
}

module.exports = { containsNode, finalizerMayOverrideExit, scopeOwner, throwCanReachTarget };
