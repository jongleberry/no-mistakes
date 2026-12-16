"use strict";

const { hasStatement } = require("./pagination-control-flow");
const { alwaysExits } = require("./test-no-delayed-rejects-abrupt");
const { safeDataPropertyRead } = require("./pagination-safe-member");
const { mayThrow } = require("./test-no-delayed-rejects-transfers");

// Awaited or called expressions can complete abruptly even without a literal throw. That
// matters only when an enclosing catch can recover the completion before a fallback return.
function mayCompleteNormally(statement, context = null) {
  if (!statement || typeof statement.type !== "string") return true;
  if (/^(Return|Throw|Break|Continue)Statement$/.test(statement.type)) return false;
  if (statement.type === "BlockStatement") {
    return statement.body.every((child) => mayCompleteNormally(child, context));
  }
  if (statement.type === "IfStatement") {
    return (
      statement.alternate === null ||
      mayCompleteNormally(statement.consequent, context) ||
      mayCompleteNormally(statement.alternate, context)
    );
  }
  if (statement.type === "TryStatement") {
    if (statement.finalizer && !mayCompleteNormally(statement.finalizer, context)) return false;
    if (mayCompleteNormally(statement.block, context)) return true;
    return (
      statement.handler !== null &&
      statementCompletionMayThrow(statement.block, context) &&
      mayCompleteNormally(statement.handler.body, context)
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
    return mayCompleteNormally(statement.body, context);
  }
  return true;
}

function catchBindingMayThrow(param) {
  return param?.type === "ArrayPattern" || param?.type === "ObjectPattern";
}

function completionMayThrow(statement, context = null) {
  if (!statement || typeof statement.type !== "string" || /Function/.test(statement.type)) {
    return false;
  }
  if (
    statement.type === "AwaitExpression" ||
    statement.type === "CallExpression" ||
    statement.type === "NewExpression" ||
    statement.type === "TaggedTemplateExpression" ||
    statement.type === "YieldExpression"
  ) {
    return true;
  }
  if (statement.type === "SpreadElement") return true;
  if (statement.type === "MemberExpression") {
    if (completionMayThrow(statement.object, context)) return true;
    if (statement.computed && completionMayThrow(statement.property, context)) return true;
    return !safeDataPropertyRead(statement, context);
  }
  if (statement.type === "TryStatement") {
    if (statement.finalizer && !mayCompleteNormally(statement.finalizer, context)) {
      return completionMayThrow(statement.finalizer, context);
    }
    if (completionMayThrow(statement.finalizer, context)) return true;
    if (statement.handler === null) return completionMayThrow(statement.block, context);
    if (!statementCompletionMayThrow(statement.block, context)) return false;
    if (catchBindingMayThrow(statement.handler.param)) return true;
    return completionMayThrow(statement.handler.body, context);
  }
  return Object.keys(statement).some((key) => {
    if (key === "parent") return false;
    const value = statement[key];
    return Array.isArray(value)
      ? value.some((child) => completionMayThrow(child, context))
      : completionMayThrow(value, context);
  });
}

function statementCompletionMayThrow(statement, context = null) {
  return statement !== null && (mayThrow(statement) || completionMayThrow(statement, context));
}

function catchMayCompleteNormally(statement, context = null) {
  if (!statement || typeof statement.type !== "string" || /Function/.test(statement.type)) {
    return false;
  }
  if (
    statement.type === "TryStatement" &&
    statement.handler !== null &&
    (!statement.finalizer || mayCompleteNormally(statement.finalizer, context)) &&
    statementCompletionMayThrow(statement.block, context) &&
    mayCompleteNormally(statement.handler.body, context)
  ) {
    return true;
  }
  return Object.keys(statement).some((key) => {
    if (key === "parent") return false;
    const value = statement[key];
    return Array.isArray(value)
      ? value.some((child) => catchMayCompleteNormally(child, context))
      : catchMayCompleteNormally(value, context);
  });
}

function exitSurvivesLocalRecovery(statement, context = null) {
  return alwaysExits(statement) && !catchMayCompleteNormally(statement, context);
}

module.exports = {
  catchMayCompleteNormally,
  completionMayThrow,
  exitSurvivesLocalRecovery,
  statementCompletionMayThrow,
};
