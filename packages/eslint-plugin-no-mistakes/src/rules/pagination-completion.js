"use strict";

const { hasStatement } = require("./pagination-control-flow");
const { alwaysExits } = require("./test-no-delayed-rejects-abrupt");
const { mayThrow } = require("./test-no-delayed-rejects-transfers");

// Awaited or called expressions can complete abruptly even without a literal throw. That
// matters only when an enclosing catch can recover the completion before a fallback return.
function mayCompleteNormally(statement) {
  if (!statement || typeof statement.type !== "string") return true;
  if (/^(Return|Throw|Break|Continue)Statement$/.test(statement.type)) return false;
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
    statement.type === "MemberExpression" ||
    statement.type === "NewExpression" ||
    statement.type === "TaggedTemplateExpression" ||
    statement.type === "YieldExpression"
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

module.exports = {
  catchMayCompleteNormally,
  completionMayThrow,
  exitSurvivesLocalRecovery,
  statementCompletionMayThrow,
};
