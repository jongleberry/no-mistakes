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
function mayCompleteNormally(statement) {
  if (!statement || typeof statement.type !== "string") return true;
  if (statement.type === "ReturnStatement" || statement.type === "ThrowStatement") return false;
  if (statement.type === "BreakStatement" || statement.type === "ContinueStatement") return false;
  if (statement.type === "BlockStatement") {
    return statement.body.every((child) => mayCompleteNormally(child));
  }
  if (statement.type === "IfStatement") {
    return (
      statement.alternate === null ||
      mayCompleteNormally(statement.consequent) ||
      mayCompleteNormally(statement.alternate)
    );
  }
  if (statement.type === "TryStatement") {
    if (statement.finalizer && !mayCompleteNormally(statement.finalizer)) return false;
    if (mayCompleteNormally(statement.block)) return true;
    return (
      statement.handler !== null &&
      statementCompletionMayThrow(statement.block) &&
      mayCompleteNormally(statement.handler.body)
    );
  }
  if (statement.type === "WhileStatement" || statement.type === "ForStatement") {
    const infinite =
      statement.test === null ||
      (statement.test.type === "Literal" && statement.test.value === true);
    return !infinite || hasStatement(statement.body, "BreakStatement");
  }
  if (statement.type === "DoWhileStatement") {
    if (hasStatement(statement.body, "BreakStatement")) return true;
    if (statement.test.type === "Literal" && statement.test.value === true) return false;
    return mayCompleteNormally(statement.body);
  }
  return true;
}

function completionMayThrow(statement) {
  if (!statement || typeof statement.type !== "string" || /Function/.test(statement.type)) {
    return false;
  }
  if (
    statement.type === "AwaitExpression" ||
    statement.type === "CallExpression" ||
    statement.type === "NewExpression"
  ) {
    return true;
  }
  if (statement.type === "TryStatement") {
    if (statement.finalizer && !mayCompleteNormally(statement.finalizer)) {
      return completionMayThrow(statement.finalizer);
    }
    if (completionMayThrow(statement.finalizer)) return true;
    if (statement.handler === null) return completionMayThrow(statement.block);
    return (
      statementCompletionMayThrow(statement.block) && completionMayThrow(statement.handler.body)
    );
  }
  return Object.keys(statement).some((key) => {
    if (key === "parent") return false;
    const value = statement[key];
    return Array.isArray(value)
      ? value.some((child) => completionMayThrow(child))
      : completionMayThrow(value);
  });
}

function statementCompletionMayThrow(statement) {
  return statement !== null && (mayThrow(statement) || completionMayThrow(statement));
}

function catchMayCompleteNormally(statement) {
  if (!statement || typeof statement.type !== "string" || /Function/.test(statement.type)) {
    return false;
  }
  if (
    statement.type === "TryStatement" &&
    statement.handler !== null &&
    (!statement.finalizer || mayCompleteNormally(statement.finalizer)) &&
    statementCompletionMayThrow(statement.block) &&
    mayCompleteNormally(statement.handler.body)
  ) {
    return true;
  }
  return Object.keys(statement).some((key) => {
    if (key === "parent") return false;
    const value = statement[key];
    return Array.isArray(value)
      ? value.some((child) => catchMayCompleteNormally(child))
      : catchMayCompleteNormally(value);
  });
}

function exitSurvivesLocalRecovery(statement) {
  return alwaysExits(statement) && !catchMayCompleteNormally(statement);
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
    if (alwaysReturns(statement) && !catchMayCompleteNormally(statement)) return exitKind;
  }
  return "none";
}

function continuationExitPreventsRepeat(caught, loops) {
  const innerLoop = loops[0];
  const outerLoop = loops[loops.length - 1];
  if (innerLoop.body?.type !== "BlockStatement") {
    return false;
  }
  const loopBodies = new Set(loops.map((loop) => loop.body));
  let current = caught;
  let scanContinuation = true;
  let exitProven = exitSurvivesLocalRecovery(caught.handler.body);
  let exitMayThrow = false;
  let recoveryMayThrow =
    statementCompletionMayThrow(caught.handler.body) ||
    statementCompletionMayThrow(caught.finalizer);
  while (current !== outerLoop.body) {
    if (loopBodies.has(current) && !exitProven) return false;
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
      if (sensitive && !exitSurvivesLocalRecovery(parent.handler.body)) {
        exitProven = false;
        exitMayThrow = false;
        scanContinuation = true;
      }
      recoveryMayThrow = sensitive && statementCompletionMayThrow(parent.handler.body);
    }
    if (parent.type === "TryStatement" && current !== parent.finalizer) {
      recoveryMayThrow ||= statementCompletionMayThrow(parent.finalizer);
    }
    current = parent;
  }
  return exitProven;
}

function catchMayRepeatLoop(exit, target) {
  const caught = catchingTry(exit);
  if (caught === null) return false;
  const loops = sharedLoops(exit, target);
  const inner = loops[0];
  if (inner === undefined || !containsNode(inner, caught.handler)) return false;
  if (jumpMayReachTarget(caught.handler.body)) return true;
  const handlerMayThrow = statementCompletionMayThrow(caught.handler.body);
  return (
    (!exitSurvivesLocalRecovery(caught.handler.body) || handlerMayThrow) &&
    !continuationExitPreventsRepeat(caught, loops)
  );
}

module.exports = { catchMayRepeatLoop, completionMayThrow };
