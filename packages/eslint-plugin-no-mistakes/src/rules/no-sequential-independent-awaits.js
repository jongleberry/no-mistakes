"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { traverse, unwrapExpression } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");

function joinsRun(expression, ignored) {
  if (expression?.type !== "AwaitExpression") return false;
  const argument = unwrapExpression(expression.argument);
  // Awaiting an existing promise does not initiate another read.
  if (argument.type === "Identifier" || argument.type === "MemberExpression") return false;
  if (argument.type !== "CallExpression") return true;
  const callee = unwrapExpression(argument.callee);
  if (callee.type === "Identifier") return !ignored.has(callee.name);
  if (callee.type !== "MemberExpression") return true;
  const name = callee.computed ? callee.property.value : callee.property.name;
  return !ignored.has(name);
}

function awaitedStatement(statement, context, ignored) {
  if (statement.type === "VariableDeclaration" && statement.declarations.length === 1) {
    const awaited = unwrapExpression(statement.declarations[0].init);
    if (joinsRun(awaited, ignored)) {
      return context.sourceCode.getDeclaredVariables(statement);
    }
  }
  if (statement.type !== "ExpressionStatement") return null;
  const expression = unwrapExpression(statement.expression);
  if (joinsRun(expression, ignored)) return [];
  if (
    expression.type !== "AssignmentExpression" ||
    expression.operator !== "=" ||
    expression.left.type !== "Identifier"
  )
    return null;
  const awaited = unwrapExpression(expression.right);
  const variable = resolveVariable(expression.left, context);
  return variable && joinsRun(awaited, ignored) ? [variable] : null;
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
          ignoreCallees: { type: "array", items: { type: "string" } },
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
    const minRun = context.options[0]?.minRun ?? 3;
    const ignored = new Set(context.options[0]?.ignoreCallees);
    const suppressed = ruleSuppression(context, "no-sequential-independent-awaits");
    function check(statements) {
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
        check(node.body);
      },
      SwitchCase(node) {
        check(node.consequent);
      },
    };
  },
);
