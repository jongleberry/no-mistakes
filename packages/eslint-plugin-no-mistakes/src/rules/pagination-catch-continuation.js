"use strict";

const { listStatements, statementList } = require("./pagination-statement-lists");
const {
  catchMayCompleteNormally,
  completionMayThrow,
  exitSurvivesLocalRecovery,
  statementCompletionMayThrow,
} = require("./pagination-completion");
const { alwaysReturns } = require("./test-no-delayed-rejects-abrupt");
const {
  catchingTry,
  containsNode,
  hasStatement,
  jumpEscapesSubtree,
  jumpMayReachTarget,
  sharedLoops,
} = require("./pagination-control-flow");

// A catch that merely falls through repeats the loop only when the continuation after its
// try can reach the loop back edge. Only an unconditional return without intervening jumps or
// nested throws proves that it cannot; unclear control flow keeps the growth rather than
// risking a missed comparison.
function continuationScan(statements, index, target = null, context = null) {
  let exitMayThrow = false;
  for (const statement of statements.slice(index + 1)) {
    if (target !== null && containsNode(statement, target)) return "target";
    exitMayThrow ||= completionMayThrow(statement, context);
    const exitKind = exitMayThrow ? "throwing-exit" : "exit";
    if (statement.type === "ReturnStatement") return exitKind;
    if (
      hasStatement(statement, "BreakStatement") ||
      hasStatement(statement, "ContinueStatement") ||
      hasStatement(statement, "ThrowStatement")
    ) {
      return "unclear";
    }
    if (alwaysReturns(statement) && !catchMayCompleteNormally(statement, context)) return exitKind;
  }
  return "none";
}

// A finally that finishes normally resumes a pending jump or throw from its try or handler.
// That pending completion skips every fallback after the try unless the finalizer itself exits.
// A catch clears exceptions from the try block, so only the handler's own throwing completion
// matters when one is present.
function finalizerMayResumeThrow(statement, context = null) {
  if (statement.handler === null) return statementCompletionMayThrow(statement.block, context);
  return statementCompletionMayThrow(statement.handler.body, context);
}

function finalizerMayResumeJump(statement) {
  return (
    jumpEscapesSubtree(statement.block) ||
    (statement.handler !== null && jumpEscapesSubtree(statement.handler.body))
  );
}

function continuationExitPrevents(caught, loops, target = null, context = null) {
  const innerLoop = loops[0];
  const outerLoop = loops[loops.length - 1];
  const repeating = innerLoop !== undefined;
  if (repeating && innerLoop.body?.type !== "BlockStatement") return false;
  const boundary = repeating ? outerLoop.body : null;
  const loopBodies = new Set(loops.map((loop) => loop.body));
  let current = caught;
  let scanContinuation = true;
  let exitProven = exitSurvivesLocalRecovery(caught.handler.body, context);
  let exitMayThrow = false;
  let recoveryMayThrow =
    statementCompletionMayThrow(caught.handler.body, context) ||
    statementCompletionMayThrow(caught.finalizer, context);
  while (current !== boundary) {
    if (repeating && loopBodies.has(current) && !exitProven) return false;
    const parent = current.parent;
    if (!parent) return false;
    if (statementList(parent) !== null) {
      const statements = listStatements(parent);
      const after = statements.slice(statements.indexOf(current) + 1);
      const targetAfter =
        target !== null && after.some((statement) => containsNode(statement, target));
      if (!scanContinuation && targetAfter) {
        return exitProven;
      }
      if (scanContinuation) {
        const scan = continuationScan(statements, statements.indexOf(current), target, context);
        if (scan === "target") return exitProven;
        if (scan === "unclear") return false;
        if (scan === "exit" || scan === "throwing-exit") {
          exitProven = true;
          exitMayThrow = scan === "throwing-exit";
          scanContinuation = false;
        }
      }
    }
    if (parent.type === "TryStatement" && parent.handler !== null && current === parent.block) {
      if (jumpMayReachTarget(parent.handler.body)) return false;
      const sensitive = recoveryMayThrow || exitMayThrow;
      if (sensitive && !exitSurvivesLocalRecovery(parent.handler.body, context)) {
        exitProven = false;
        exitMayThrow = false;
        scanContinuation = true;
      }
      recoveryMayThrow = sensitive && statementCompletionMayThrow(parent.handler.body, context);
    }
    if (parent.type === "TryStatement" && current !== parent.finalizer) {
      recoveryMayThrow ||= statementCompletionMayThrow(parent.finalizer, context);
    }
    if (parent.type === "TryStatement" && current === parent.finalizer && !exitProven) {
      if (finalizerMayResumeJump(parent)) return false;
      recoveryMayThrow ||= finalizerMayResumeThrow(parent, context);
    }
    current = parent;
  }
  return repeating ? exitProven : false;
}

function catchMayRepeatLoop(exit, target, context = null) {
  const caught = catchingTry(exit);
  if (caught === null) return false;
  const loops = sharedLoops(exit, target);
  const inner = loops[0];
  if (inner === undefined || !containsNode(inner, caught.handler)) return false;
  if (jumpMayReachTarget(caught.handler.body)) return true;
  const handlerMayThrow = statementCompletionMayThrow(caught.handler.body, context);
  return (
    (!exitSurvivesLocalRecovery(caught.handler.body, context) || handlerMayThrow) &&
    !continuationExitPrevents(caught, loops, null, context)
  );
}

module.exports = { catchMayRepeatLoop, continuationExitPrevents };
