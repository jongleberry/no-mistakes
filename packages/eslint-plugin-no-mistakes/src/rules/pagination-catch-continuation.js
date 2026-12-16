"use strict";

const { listStatements, statementList } = require("./pagination-statement-lists");
const { alwaysExits, alwaysReturns } = require("./test-no-delayed-rejects-abrupt");
const { mayThrow } = require("./test-no-delayed-rejects-transfers");
const {
  catchingTry,
  containsNode,
  hasStatement,
  jumpMayReachTarget,
  sharedLoops,
} = require("./pagination-control-flow");

// Awaited or called expressions can complete abruptly even without a literal throw. That
// matters only when an enclosing catch can recover the completion before a fallback return.
function completionMayThrow(statement) {
  return (
    hasStatement(statement, "AwaitExpression") ||
    hasStatement(statement, "CallExpression") ||
    hasStatement(statement, "NewExpression")
  );
}

// A catch that merely falls through repeats the loop only when the continuation after its
// try can reach the loop back edge. Only an unconditional return without intervening jumps or
// nested throws proves that it cannot; unclear control flow keeps the growth rather than
// risking a missed comparison.
function continuationScan(statements, index) {
  let exitMayThrow = false;
  for (const statement of statements.slice(index + 1)) {
    exitMayThrow ||= completionMayThrow(statement);
    const exitKind = exitMayThrow ? "throwing-exit" : "exit";
    if (statement.type === "ReturnStatement") return exitKind;
    if (
      hasStatement(statement, "BreakStatement") ||
      hasStatement(statement, "ContinueStatement") ||
      hasStatement(statement, "ThrowStatement")
    ) {
      return "unclear";
    }
    if (alwaysReturns(statement)) return exitKind;
  }
  return "none";
}

function continuationExitPreventsRepeat(caught, innerLoop, outerLoop) {
  if (innerLoop.body?.type !== "BlockStatement" || outerLoop.body?.type !== "BlockStatement") {
    return false;
  }
  let current = caught;
  let scanContinuation = true;
  let exitProven = alwaysExits(caught.handler.body);
  let exitMayThrow = false;
  let recoveryMayThrow = mayThrow(caught.handler.body) || completionMayThrow(caught.handler.body);
  while (current !== outerLoop.body) {
    if (current === innerLoop.body && !exitProven) return false;
    const parent = current.parent;
    if (!parent) return false;
    if (scanContinuation && statementList(parent) !== null) {
      const statements = listStatements(parent);
      const scan = continuationScan(statements, statements.indexOf(current));
      if (scan === "unclear") return false;
      if (scan === "exit" || scan === "throwing-exit") {
        exitProven = true;
        exitMayThrow = scan === "throwing-exit";
        scanContinuation = false;
      }
    }
    if (parent.type === "TryStatement" && parent.handler !== null && current === parent.block) {
      if (jumpMayReachTarget(parent.handler.body)) return false;
      const sensitive = recoveryMayThrow || exitMayThrow;
      if (sensitive && !alwaysExits(parent.handler.body)) {
        exitProven = false;
        exitMayThrow = false;
        scanContinuation = true;
      }
      recoveryMayThrow =
        sensitive && (mayThrow(parent.handler.body) || completionMayThrow(parent.handler.body));
    }
    current = parent;
  }
  return exitProven;
}

function catchMayRepeatLoop(exit, target) {
  const caught = catchingTry(exit);
  if (caught === null) return false;
  const { inner, outer } = sharedLoops(exit, target);
  if (inner === null || !containsNode(inner, caught.handler)) return false;
  if (jumpMayReachTarget(caught.handler.body)) return true;
  const handlerMayThrow = mayThrow(caught.handler.body) || completionMayThrow(caught.handler.body);
  return (
    (!alwaysExits(caught.handler.body) || handlerMayThrow) &&
    !continuationExitPreventsRepeat(caught, inner, outer)
  );
}

module.exports = { catchMayRepeatLoop };
