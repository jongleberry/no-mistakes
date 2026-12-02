"use strict";

const { childNodes, resolveVariable, unwrapTs } = require("./postgres-query-text");

const breakable = new Set([
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "WhileStatement",
  "DoWhileStatement",
  "SwitchStatement",
]);

const functionTypes = new Set([
  "FunctionDeclaration",
  "FunctionExpression",
  "ArrowFunctionExpression",
]);

function labelsLoop(label, loop) {
  for (let scope = loop.parent; scope?.type === "LabeledStatement"; scope = scope.parent) {
    if (scope.label.name === label.name) return true;
  }
  return false;
}

function breakExitsLoop(node, loop) {
  for (let scope = node.parent; scope !== loop; scope = scope.parent) {
    if (node.label) {
      if (scope.type === "LabeledStatement" && scope.label.name === node.label.name) return false;
    } else if (breakable.has(scope.type)) {
      return false;
    }
  }
  return true;
}

function continueExitsLoop(node, loop) {
  if (!node.label) return false;
  for (let scope = node.parent; scope !== loop; scope = scope.parent) {
    if (scope.type === "LabeledStatement" && scope.label.name === node.label.name) return false;
  }
  return !labelsLoop(node.label, loop);
}

function conditionFact(expression, expected, context) {
  let current = unwrapTs(expression);
  let truthy = expected;
  while (current.type === "UnaryExpression" && current.operator === "!") {
    truthy = !truthy;
    current = unwrapTs(current.argument);
  }
  if (current.type !== "Identifier") return null;
  const variable = resolveVariable(current, context);
  if (!variable || variable.defs.length !== 1 || variable.defs[0].type === "ImportBinding") {
    return null;
  }
  if (variable.references.some((reference) => reference.isWrite() && !reference.init)) return null;
  return { variable, truthy };
}

function guardConditions(node, loop, context) {
  const known = new Map();
  for (let child = node; child !== loop; child = child.parent) {
    const parent = child.parent;
    if (parent.type === "IfStatement") {
      const fact = conditionFact(parent.test, parent.consequent === child, context);
      if (fact) known.set(fact.variable, fact.truthy);
    }
  }
  return known;
}

function statementContinues(statement, known, loop, context) {
  if (statement.type === "ContinueStatement") return !continueExitsLoop(statement, loop);
  if (statement.type === "BlockStatement") {
    return statement.body.some((item) => statementContinues(item, known, loop, context));
  }
  if (statement.type !== "IfStatement") return false;
  const fact = conditionFact(statement.test, true, context);
  if (fact && known.has(fact.variable)) {
    const branch =
      known.get(fact.variable) === fact.truthy ? statement.consequent : statement.alternate;
    return Boolean(branch && statementContinues(branch, known, loop, context));
  }
  return Boolean(
    statement.alternate &&
    statementContinues(statement.consequent, known, loop, context) &&
    statementContinues(statement.alternate, known, loop, context),
  );
}

function finalizerCancels(node, loop, context) {
  let known = null;
  for (let child = node; child !== loop; child = child.parent) {
    const scope = child.parent;
    if (scope.type !== "TryStatement" || !scope.finalizer || scope.finalizer === child) continue;
    known ??= guardConditions(node, loop, context);
    if (statementContinues(scope.finalizer, known, loop, context)) return true;
  }
  return false;
}

function throwExitsLoop(node, loop) {
  for (let child = node; child.parent !== loop; child = child.parent) {
    const scope = child.parent;
    if (scope.type === "TryStatement" && scope.block === child && scope.handler) return false;
  }
  return true;
}

function hasOtherExit(node, ignored, loop, context) {
  if (ignored.has(node) || functionTypes.has(node.type)) return false;
  const exits =
    (node.type === "BreakStatement" && breakExitsLoop(node, loop)) ||
    (node.type === "ContinueStatement" && continueExitsLoop(node, loop)) ||
    (node.type === "ThrowStatement" && throwExitsLoop(node, loop)) ||
    node.type === "ReturnStatement";
  if (exits) return !finalizerCancels(node, loop, context);
  return childNodes(node).some((child) => hasOtherExit(child, ignored, loop, context));
}

module.exports = { hasOtherExit };
