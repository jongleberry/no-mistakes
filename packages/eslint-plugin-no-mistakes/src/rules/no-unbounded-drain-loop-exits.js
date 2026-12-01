"use strict";

const { childNodes } = require("./postgres-query-text");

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

function finalizerContinues(finalizer) {
  return finalizer.body.some((statement) => statement.type === "ContinueStatement");
}

function finalizerCancels(node, loop) {
  for (let child = node; child !== loop; child = child.parent) {
    const scope = child.parent;
    if (
      scope.type === "TryStatement" &&
      scope.finalizer &&
      scope.finalizer !== child &&
      finalizerContinues(scope.finalizer)
    ) {
      return true;
    }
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

function hasOtherExit(node, ignored, loop) {
  if (ignored.has(node) || functionTypes.has(node.type)) return false;
  const exits =
    (node.type === "BreakStatement" && breakExitsLoop(node, loop)) ||
    (node.type === "ContinueStatement" && continueExitsLoop(node, loop)) ||
    (node.type === "ThrowStatement" && throwExitsLoop(node, loop)) ||
    node.type === "ReturnStatement";
  if (exits) return !finalizerCancels(node, loop);
  return childNodes(node).some((child) => hasOtherExit(child, ignored, loop));
}

module.exports = { hasOtherExit };
