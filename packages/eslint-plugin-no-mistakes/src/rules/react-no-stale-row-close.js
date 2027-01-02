"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveRuntimeVariable, isReassigned } = require("./async-target-bindings");
const { directImport } = require("./direct-import");

const { markContinuation } = require("./react-row-continuation");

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

function afterAwait(node, suspended) {
  for (let current = node; current; current = current.parent) {
    if (isFunction(current)) return false;
    // Computed keys and static fields execute now. Instance initializers run later.
    const parent = current.parent;
    if (
      ["PropertyDefinition", "AccessorProperty"].includes(parent?.type) &&
      parent.value === current &&
      !parent.static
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
    const setters = (context.options[0]?.setters ?? []).map((pattern) => new RegExp(pattern));
    if (!setters.length) return {};
    const suspended = new WeakSet();
    const skipped = new WeakSet();
    const caughtBeforeAwait = new WeakSet();
    const patterns = new WeakSet();
    const state = { suspended, skipped, patterns };
    function resumePattern(node) {
      if (patterns.has(node)) markContinuation(node, state);
    }
    const suppressed = ruleSuppression(context, "react-no-stale-row-close");
    return {
      "VariableDeclarator:exit": resumePattern,
      "AssignmentExpression:exit": resumePattern,
      ":matches(ReturnStatement, ThrowStatement):exit"(node) {
        // Both exits enter finally. Only a caught throw can resume after try.
        for (let child = node; child.parent; child = child.parent) {
          const parent = child.parent;
          if (isFunction(parent)) return;
          if (parent.type !== "TryStatement" || child !== parent.block) continue;
          if (!suspended.has(child)) skipped.add(child);
          if (node.type === "ThrowStatement" && parent.handler) {
            if (!suspended.has(child)) caughtBeforeAwait.add(parent);
            return;
          }
        }
      },
      "BreakStatement, ContinueStatement"(node) {
        // An earlier jump can bypass a later await in a mandatory body.
        for (let p = node.parent; p; p = p.parent) {
          if (p.type === "TryStatement" && !suspended.has(p.block)) skipped.add(p.block);
          if (node.label && p.type === "LabeledStatement" && p.label.name === node.label.name) {
            skipped.add(p);
            return;
          }
          if (p.type === "DoWhileStatement") {
            skipped.add(p.body);
            if (node.type === "BreakStatement" || node.label) skipped.add(p);
            if (!node.label) return;
          }
          if (
            !node.label &&
            (["WhileStatement", "ForStatement", "ForInStatement", "ForOfStatement"].includes(
              p.type,
            ) ||
              (node.type === "BreakStatement" && p.type === "SwitchStatement"))
          )
            return;
        }
      },
      ForOfStatement(node) {
        if (node.await) {
          suspended.add(node.left);
          suspended.add(node.body);
        }
      },
      "ForOfStatement:exit"(node) {
        // Even an empty async iterator awaits its first next() result.
        if (node.await) markContinuation(node, state);
      },
      "AwaitExpression:exit"(node) {
        markContinuation(node, state);
      },
      "TryStatement:exit"(node) {
        if (
          (suspended.has(node.block) && !caughtBeforeAwait.has(node)) ||
          suspended.has(node.finalizer)
        )
          markContinuation(node, state);
      },
      CallExpression(node) {
        const id = unwrapExpression(node.callee);
        if (
          id.type !== "Identifier" ||
          node.arguments.length !== 1 ||
          !setters.some((pattern) => pattern.test(id.name))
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
