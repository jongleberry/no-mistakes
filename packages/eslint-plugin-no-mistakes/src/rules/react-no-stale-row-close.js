"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { unwrapExpression } = require("./async-ast");
const { resolveRuntimeVariable, isReassigned } = require("./async-target-bindings");
const { directImport } = require("./direct-import");

function stateSetter(id, context) {
  const def = resolveRuntimeVariable(id, context)?.defs[0];
  if (
    def?.type !== "Variable" ||
    def.node.id.type !== "ArrayPattern" ||
    def.node.id.elements[1] !== def.name ||
    isReassigned(id, context)
  )
    return false;
  const init = unwrapExpression(def.node.init);
  return (
    init?.type === "CallExpression" &&
    directImport(init.callee, context, "react", true) === "useState"
  );
}

// Mark only regions reached after the await completes. A conditional arm
// cannot establish that the surrounding block suspended.
function markContinuation(node, suspended) {
  let child = node;
  for (let parent = node.parent; parent; child = parent, parent = parent.parent) {
    switch (parent.type) {
      case "BlockStatement":
        suspended.add(parent);
        break;
      case "IfStatement":
        if (parent.test !== child) return;
        suspended.add(parent.consequent);
        if (parent.alternate) suspended.add(parent.alternate);
        break;
      case "CallExpression":
        if (parent.optional || parent.callee.type === "ChainExpression") return;
        break;
      case "AssignmentExpression":
        if (parent.operator !== "=") return;
        break;
      case "LogicalExpression":
        if (parent.left !== child) return;
        break;
      case "UnaryExpression":
      case "BinaryExpression":
      case "VariableDeclarator":
      case "VariableDeclaration":
      case "ExpressionStatement":
      case "TSAsExpression":
      case "TSNonNullExpression":
        break;
      default:
        return;
    }
  }
}

function afterAwait(node, suspended) {
  for (let current = node; current; current = current.parent) {
    if (
      [
        "FunctionDeclaration",
        "ArrowFunctionExpression",
        "FunctionExpression",
        "PropertyDefinition",
      ].includes(current.type)
    )
      return false;
    if (suspended.has(current)) return true;
  }
  return false;
}

module.exports = {
  meta: {
    type: "problem",
    docs: { description: "Prevent a completed save from closing another row", recommended: false },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: { setters: { type: "array", items: { type: "string", format: "regex" } } },
      },
    ],
    messages: {
      stale:
        "Another row may have opened during the await. Use a state updater that clears only the saved row.",
    },
  },
  create(context) {
    const patterns = (context.options[0]?.setters ?? []).map((pattern) => new RegExp(pattern));
    if (!patterns.length) return {};
    const suspended = new WeakSet();
    const suppressed = ruleSuppression(context, "react-no-stale-row-close");
    return {
      "AwaitExpression:exit"(node) {
        markContinuation(node, suspended);
      },
      CallExpression(node) {
        const id = unwrapExpression(node.callee);
        if (
          id.type !== "Identifier" ||
          node.arguments.length !== 1 ||
          !patterns.some((pattern) => pattern.test(id.name))
        )
          return;
        const value = unwrapExpression(node.arguments[0]);
        if (
          value.type === "Literal" &&
          value.value === null &&
          afterAwait(node, suspended) &&
          stateSetter(id, context) &&
          !suppressed(node)
        )
          context.report({ node, messageId: "stale" });
      },
    };
  },
};
