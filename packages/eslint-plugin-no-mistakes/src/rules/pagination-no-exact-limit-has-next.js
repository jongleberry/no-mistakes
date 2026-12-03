"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { findContainingFunction, unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");

function exactLimitComparison(node) {
  const expression = unwrapExpression(node);
  if (expression?.type !== "BinaryExpression") return null;
  const { operator } = expression;
  const equality = operator === "===" || operator === "==";
  const left = unwrapExpression(expression.left);
  const right = unwrapExpression(expression.right);
  if (equality || operator === ">=") {
    if (
      memberPropertyName(left) === "length" &&
      right?.type === "Identifier" &&
      right.name === "limit"
    ) {
      return { rows: left.object, limit: right };
    }
  }
  if (equality || operator === "<=") {
    if (
      memberPropertyName(right) === "length" &&
      left?.type === "Identifier" &&
      left.name === "limit"
    ) {
      return { rows: right.object, limit: left };
    }
  }
  return null;
}

function fetchedListCall(rows, context) {
  const init = unwrapExpression(stableConstInitializer(unwrapExpression(rows), context, new Set()));
  const call = init?.type === "AwaitExpression" ? unwrapExpression(init.argument) : init;
  if (
    call?.type !== "CallExpression" ||
    memberPropertyName(unwrapExpression(call.callee)) === "slice"
  ) {
    return null;
  }
  return call;
}

function overfetches(init, limit, context) {
  const limitVariable = resolveVariable(limit, context);
  const fetchFunction = findContainingFunction(init);
  if (
    limitVariable?.references.some((reference) => {
      if (!reference.isWrite()) return false;
      const { identifier } = reference;
      return (
        (!reference.init && findContainingFunction(identifier) !== fetchFunction) ||
        (identifier.range[0] >= init.range[0] && identifier.range[0] < limit.range[0])
      );
    })
  ) {
    return false;
  }

  function plusOne(node) {
    const expr = unwrapExpression(node);
    if (expr?.type !== "BinaryExpression" || expr.operator !== "+") return false;
    const left = unwrapExpression(expr.left);
    const right = unwrapExpression(expr.right);
    const one = (value) => value?.type === "Literal" && value.value === 1;
    const bound = (value) =>
      value?.type === "Identifier" &&
      value.name === limit.name &&
      resolveVariable(value, context) === limitVariable;
    return (one(left) && bound(right)) || (one(right) && bound(left));
  }

  let value = init;
  while (value?.type === "CallExpression") {
    const callee = unwrapExpression(value.callee);
    const method = memberPropertyName(callee);
    if (method === "limit" || method === "take") return plusOne(value.arguments[0]);
    if (
      ["offset", "skip", "orderBy"].includes(method) ||
      (value.arguments.length === 0 && ["execute", "fetch", "all"].includes(method))
    ) {
      value = unwrapExpression(callee.object);
      continue;
    }
    if (
      value.arguments.length === 1 &&
      (callee.type === "Identifier" ||
        (callee.type === "MemberExpression" && method !== "slice")) &&
      plusOne(value.arguments[0])
    ) {
      return true;
    }
    return value.arguments.some((argument) => {
      const options = unwrapExpression(argument);
      if (options?.type !== "ObjectExpression") return false;
      // Work backwards because a spread or computed key can replace the page size.
      for (let index = options.properties.length - 1; index >= 0; index--) {
        const property = options.properties[index];
        if (property.type !== "Property" || property.computed) return false;
        if (["limit", "take"].includes(property.key.name ?? property.key.value)) {
          return plusOne(property.value);
        }
      }
      return false;
    });
  }
  return false;
}

module.exports = rule(
  {
    type: "problem",
    docs: { description: "avoid false next pages at an exact page limit", recommended: false },
    schema: [
      {
        type: "object",
        properties: {
          names: { type: "array", items: { type: "string", minLength: 1 }, uniqueItems: true },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      exactLimit: "Fetch limit + 1 rows, check rows.length > limit, and slice the page to limit.",
    },
  },
  (context) => {
    const names = new Set(context.options[0]?.names ?? ["hasNext", "hasMore"]);
    const suppressed = ruleSuppression(context, "pagination-no-exact-limit-has-next");
    function check(node, name, value) {
      if (!names.has(name)) return;
      const comparison = exactLimitComparison(value);
      if (!comparison || suppressed(node)) return;
      const call = fetchedListCall(comparison.rows, context);
      if (!call || overfetches(call, comparison.limit, context)) return;
      context.report({ node, messageId: "exactLimit" });
    }
    return {
      VariableDeclarator(node) {
        if (node.id.type === "Identifier") check(node, node.id.name, node.init);
      },
      AssignmentExpression(node) {
        if (node.operator !== "=") return;
        const name =
          node.left.type === "Identifier" ? node.left.name : memberPropertyName(node.left);
        check(node, name, node.right);
      },
      Property(node) {
        if (node.parent.type !== "ObjectExpression") return;
        const name = node.computed ? node.key.value : (node.key.name ?? node.key.value);
        check(node, name, node.value);
      },
    };
  },
);
