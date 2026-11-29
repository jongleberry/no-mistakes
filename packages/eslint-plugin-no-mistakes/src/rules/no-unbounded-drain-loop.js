"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { childNodes, resolveVariable, unwrapTs } = require("./postgres-query-text");
const {
  callDisposition,
  executorBindings,
  executorOptionDefaults,
  executorOptionSchema,
  memberPropertyName,
} = require("./postgres-executor");
const { reportUnanalyzable, unanalyzablePolicy } = require("./postgres-unanalyzable");

const ruleId = "no-unbounded-drain-loop";

function zeroTest(node) {
  if (node.type === "UnaryExpression" && node.operator === "!") return unwrapTs(node.argument);
  if (node.type !== "BinaryExpression" || node.operator !== "===") return null;
  const left = unwrapTs(node.left);
  const right = unwrapTs(node.right);
  if (left.type === "Literal" && left.value === 0) return right;
  if (right.type === "Literal" && right.value === 0) return left;
  return null;
}

function guardedBreak(statement) {
  if (statement.type !== "IfStatement" || statement.alternate) return null;
  const branch = statement.consequent;
  const exit =
    branch.type === "BlockStatement" && branch.body.length === 1 ? branch.body[0] : branch;
  return exit.type === "BreakStatement" && !exit.label ? exit : null;
}

function resultBinding(test, context) {
  let expression = zeroTest(unwrapTs(test));
  if (!expression) return null;
  let property = null;
  if (expression.type === "MemberExpression") {
    property = memberPropertyName(expression);
    if (property === "length") {
      expression = unwrapTs(expression.object);
      if (expression.type === "MemberExpression") {
        property = memberPropertyName(expression) === "rows" ? "rows.length" : null;
        if (!property) return null;
      } else {
        property = "destructuredRows.length";
      }
    }
    if (!property) return null;
    if (expression.type === "MemberExpression") expression = unwrapTs(expression.object);
  }
  if (expression.type !== "Identifier") return null;
  const variable = resolveVariable(expression, context);
  if (variable?.defs.length !== 1) return null;
  const [definition] = variable.defs;
  if (definition.type !== "Variable" || definition.parent.kind !== "const") return null;
  const { id } = definition.node;
  if (id.type === "Identifier") {
    return property === "rowCount" || property === "rows.length" ? definition : null;
  }
  if (id.type !== "ObjectPattern") return null;
  const field = id.properties.find(
    (item) => item.type === "Property" && !item.computed && item.value === definition.name,
  );
  const key = field?.key.name ?? field?.key.value;
  return (key === "rowCount" && property === null) ||
    (key === "rows" && property === "destructuredRows.length")
    ? definition
    : null;
}

const breakable = new Set([
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "WhileStatement",
  "DoWhileStatement",
  "SwitchStatement",
]);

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

function throwExitsLoop(node, loop) {
  for (let child = node; child.parent !== loop; child = child.parent) {
    const scope = child.parent;
    if (scope.type === "TryStatement" && scope.block === child && scope.handler) return false;
  }
  return true;
}

function hasOtherExit(node, exit, loop) {
  if (node === exit) return false;
  if (
    ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"].includes(node.type)
  ) {
    return false;
  }
  if (node.type === "BreakStatement") return breakExitsLoop(node, loop);
  if (node.type === "ThrowStatement") return throwExitsLoop(node, loop);
  if (node.type === "ReturnStatement") return true;
  return childNodes(node).some((child) => hasOtherExit(child, exit, loop));
}

function drainStatus(loop, context, bindings) {
  const test = unwrapTs(loop.test);
  if (test && (test.type !== "Literal" || test.value !== true)) return null;
  if (loop.body.type !== "BlockStatement") return null;
  const statements = loop.body.body;
  for (const [index, statement] of statements.entries()) {
    const exit = guardedBreak(statement);
    if (!exit) continue;
    const definition = resultBinding(statement.test, context);
    if (!definition || !statements.slice(0, index).includes(definition.parent)) continue;
    const awaited = unwrapTs(definition.node.init);
    if (awaited?.type !== "AwaitExpression") continue;
    const call = unwrapTs(awaited.argument);
    if (call.type !== "CallExpression") continue;
    const status = callDisposition(call, bindings);
    if (status && !hasOtherExit(loop.body, exit, loop)) return status;
  }
  return null;
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "require a bound on PostgreSQL drain loops that stop only on an empty result",
      recommended: false,
    },
    schema: [executorOptionSchema()],
    messages: {
      unboundedDrain:
        "This database drain loop stops only on an empty result. Add a maximum batch count or a deadline.",
      unanalyzable:
        "Use a static module specifier for this drain loop's executor so its bound can be checked.",
    },
  },
  (context) => {
    const configured = context.options[0];
    const options = executorOptionDefaults(configured);
    const suppressed = ruleSuppression(context, ruleId);
    let bindings;

    function check(node) {
      if (suppressed(node)) return;
      const status = drainStatus(node, context, bindings);
      if (status === "call") context.report({ node, messageId: "unboundedDrain" });
      if (status === "unresolved") {
        reportUnanalyzable(context, node, unanalyzablePolicy(configured));
      }
    }

    return {
      Program(node) {
        bindings = executorBindings(node, options, context.filename, context);
      },
      ForStatement: check,
      WhileStatement: check,
      DoWhileStatement: check,
    };
  },
);
