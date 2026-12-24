"use strict";

const transparentExpressionTypes = new Set([
  "ChainExpression",
  "ParenthesizedExpression",
  "TSNonNullExpression",
  "TSAsExpression",
  "TSTypeAssertion",
  "TSSatisfiesExpression",
  "TSInstantiationExpression",
  "TypeCastExpression",
]);

function isFunction(node) {
  return (
    node?.type === "ArrowFunctionExpression" ||
    node?.type === "FunctionDeclaration" ||
    node?.type === "FunctionExpression"
  );
}

function findContainingFunction(node) {
  let current = node.parent;
  while (current) {
    if (isFunction(current)) return current;
    current = current.parent;
  }
}

function findContainingRoot(node) {
  return findContainingFunction(node) ?? findProgram(node);
}

function findProgram(node) {
  let current = node;
  while (current) {
    if (current.type === "Program") return current;
    current = current.parent;
  }
}

function isTransparentExpression(node) {
  return transparentExpressionTypes.has(node?.type);
}

function unwrapExpression(node) {
  let current = node;
  while (isTransparentExpression(current)) current = current.expression;
  return current;
}

function unwrapSequence(node) {
  let current = unwrapExpression(node);
  while (current?.type === "SequenceExpression") {
    current = unwrapExpression(current.expressions.at(-1));
  }
  return current;
}

function unwrapTransparentParent(node) {
  let current = node;
  while (isTransparentExpression(current.parent)) current = current.parent;
  return current;
}

// The outermost expression whose value is this promise, as in `ready && send()`.
// `promise && other` drops the promise.
function selectedExpression(node) {
  let current = unwrapTransparentParent(node);
  for (;;) {
    const { parent } = current;
    const selected =
      (parent?.type === "ConditionalExpression" && parent.test !== current) ||
      (parent?.type === "LogicalExpression" &&
        (parent.right === current || parent.operator !== "&&"));
    if (!selected) return current;
    current = unwrapTransparentParent(parent);
  }
}

function visitorKeys(context, node) {
  return context.sourceCode.visitorKeys[node.type] || [];
}

function traverse(context, node, visit, root = node) {
  if (!node) return;
  if (node !== root && isFunction(node)) return;
  visit(node);
  for (const key of visitorKeys(context, node)) {
    const value = node[key];
    if (Array.isArray(value)) {
      for (const child of value) {
        if (child?.type) traverse(context, child, visit, root);
      }
    } else if (value?.type) {
      traverse(context, value, visit, root);
    }
  }
}

function isUnconditionalBeforeReturn(node, block) {
  let current = node;
  while (current && current !== block) {
    const parent = current.parent;
    if (parent && isTransparentExpression(parent) && parent.type !== "ChainExpression") {
      current = parent;
      continue;
    }
    if (!parent || parent.type === "IfStatement" || parent.type.endsWith("Expression")) {
      return false;
    }
    if (
      parent.type.endsWith("Statement") &&
      parent.type !== "ExpressionStatement" &&
      parent.type !== "BlockStatement"
    ) {
      return false;
    }
    current = parent;
  }
  return current === block;
}

function returnValues(context, fn) {
  const values = [];
  traverse(
    context,
    fn.body,
    (child) => {
      if (child.type === "ReturnStatement") values.push(child.argument || null);
    },
    fn,
  );
  return values;
}

module.exports = {
  findContainingFunction,
  findContainingRoot,
  isFunction,
  isTransparentExpression,
  isUnconditionalBeforeReturn,
  returnValues,
  selectedExpression,
  traverse,
  unwrapExpression,
  unwrapSequence,
  unwrapTransparentParent,
};
