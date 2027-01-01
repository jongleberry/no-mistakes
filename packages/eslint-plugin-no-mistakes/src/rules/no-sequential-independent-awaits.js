"use strict";

const { checkReads } = require("./independent-reads");
const { rule } = require("../helpers");
const { directTestFlow } = require("./playwright-direct-test-flow");
const { ruleSuppression } = require("../rule-suppression");
const { traverse, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { importSelectorSchema, matchesRuntimeImport } = require("./configured-runtime-import");

function calleeName(expression) {
  const callee = unwrapExpression(expression);
  if (callee.type === "Identifier") return callee.name;
  if (callee.type === "MemberExpression") {
    return callee.computed ? callee.property.value : callee.property.name;
  }
  return undefined;
}

function isIgnoredCall(node, context, ignored) {
  return (
    node.type === "CallExpression" &&
    ignored.some((selector) =>
      typeof selector === "string"
        ? calleeName(node.callee) === selector
        : matchesRuntimeImport(node.callee, selector, context),
    )
  );
}

function containsIgnoredGate(expression, context, ignored) {
  if (!ignored.length) return false;
  const node = unwrapExpression(expression);
  if (!node) return false;
  if (node.type === "AwaitExpression") {
    return containsIgnoredGate(node.argument, context, ignored);
  }
  if (isIgnoredCall(node, context, ignored)) return true;
  if (node.type === "ConditionalExpression") {
    return (
      containsIgnoredGate(node.test, context, ignored) ||
      containsIgnoredGate(node.consequent, context, ignored) ||
      containsIgnoredGate(node.alternate, context, ignored)
    );
  }
  if (node.type === "LogicalExpression") {
    return (
      containsIgnoredGate(node.left, context, ignored) ||
      containsIgnoredGate(node.right, context, ignored)
    );
  }
  return false;
}

function awaitedStatement(statement, context, ignored) {
  function counts(awaited) {
    if (awaited?.type !== "AwaitExpression") return false;
    const operand = unwrapExpression(awaited.argument);
    if (operand.type === "Identifier" || operand.type === "MemberExpression") return false;
    return !containsIgnoredGate(operand, context, ignored);
  }
  if (statement.type === "VariableDeclaration" && statement.declarations.length === 1) {
    const awaited = unwrapExpression(statement.declarations[0].init);
    if (counts(awaited)) {
      return context.sourceCode.getDeclaredVariables(statement);
    }
  }
  if (statement.type !== "ExpressionStatement") return null;
  const expression = unwrapExpression(statement.expression);
  if (counts(expression)) return [];
  if (
    expression.type !== "AssignmentExpression" ||
    expression.operator !== "=" ||
    expression.left.type !== "Identifier"
  )
    return null;
  const awaited = unwrapExpression(expression.right);
  const variable = resolveVariable(expression.left, context);
  return variable && counts(awaited) ? [variable] : null;
}

function inspectStatement(statement, context) {
  const outerAssignment = unwrapExpression(statement.expression);
  let conditional = false;
  let writes = false;
  traverse(context, statement, (node) => {
    if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
      conditional = true;
    }
    if (
      node !== outerAssignment &&
      (node.type === "AssignmentExpression" || node.type === "UpdateExpression")
    )
      writes = true;
  });
  return { conditional, writes };
}

function referencesEarlierResult(written, statement) {
  const [start, end] = statement.range;
  for (const variable of written) {
    if (
      variable.references.some(
        (reference) =>
          reference.isRead() &&
          reference.identifier.range[0] >= start &&
          reference.identifier.range[1] <= end,
      )
    )
      return true;
  }
  return false;
}

module.exports = rule(
  {
    type: "suggestion",
    docs: { description: "batch consecutive independent awaits", recommended: false },
    schema: [
      {
        type: "object",
        properties: {
          minRun: { type: "integer", minimum: 2 },
          readCallees: { type: "array", items: importSelectorSchema },
          handleNames: { type: "array", items: { type: "string", minLength: 1 } },
          ignoreCallees: {
            type: "array",
            items: { anyOf: [{ type: "string" }, importSelectorSchema] },
          },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      sequential:
        "Batch these {{count}} independent awaits with Promise.all, a helper, or a single query.",
    },
  },
  (context) => {
    const orderedBlocks = new WeakSet();
    const minRun = context.options[0]?.minRun ?? 3;
    const ignored = context.options[0]?.ignoreCallees ?? [];
    const suppressed = ruleSuppression(context, "no-sequential-independent-awaits");
    function check(statements) {
      if (context.options[0]?.readCallees) {
        checkReads(
          statements,
          context,
          (call) => isIgnoredCall(call, context, ignored),
          (node, count) => {
            if (count >= minRun && !suppressed(node)) {
              context.report({ node, messageId: "sequential", data: { count } });
            }
          },
        );
        return;
      }
      let first = null;
      let count = 0;
      let independent = true;
      const written = new Set();
      function finish() {
        if (count >= minRun && independent && !suppressed(first)) {
          context.report({ node: first, messageId: "sequential", data: { count } });
        }
        first = null;
        count = 0;
        independent = true;
        written.clear();
      }
      for (const statement of statements) {
        const entry = awaitedStatement(statement, context, ignored);
        const facts = entry && inspectStatement(statement, context);
        if (!facts || facts.writes) {
          finish();
          continue;
        }
        first ??= statement;
        if (count && independent) {
          independent = !facts.conditional && !referencesEarlierResult(written, statement);
        }
        count++;
        for (const variable of entry) written.add(variable);
      }
      finish();
    }
    return {
      Program(node) {
        check(node.body);
      },
      BlockStatement(node) {
        if (orderedBlocks.has(node)) return;
        // A navigation or action changes the page observed by the next step.
        const registration = node.parent?.parent;
        if (
          registration?.type === "CallExpression" &&
          registration.arguments.at(-1) === node.parent
        ) {
          const flow = directTestFlow(registration, context);
          if (flow?.navigates || flow?.acts) {
            // The outer block is visited before its retried callbacks.
            for (const block of flow.blocks) orderedBlocks.add(block);
            return;
          }
        }
        check(node.body);
      },
      SwitchCase(node) {
        check(node.consequent);
      },
    };
  },
);
