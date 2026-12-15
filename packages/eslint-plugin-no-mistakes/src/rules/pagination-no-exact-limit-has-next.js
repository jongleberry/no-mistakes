"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { findContainingFunction, unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { createBounds, positiveInteger, rootIdentifier, sameBound } = require("./pagination-bounds");

function exactLimitComparison(node, bounds) {
  const expression = unwrapExpression(node);
  if (expression?.type !== "BinaryExpression") return null;
  const { operator } = expression;
  const equality = operator === "===" || operator === "==";
  const left = unwrapExpression(expression.left);
  const right = unwrapExpression(expression.right);
  if (equality || operator === ">=") {
    const limit = memberPropertyName(left) === "length" ? bounds.match(right) : null;
    if (limit) return { rows: left.object, limit };
  }
  if (equality || operator === "<=") {
    const limit = memberPropertyName(right) === "length" ? bounds.match(left) : null;
    if (limit) return { rows: right.object, limit };
  }
  return null;
}

function fetchedListCall(rows, context, bounds) {
  const direct = directListCall(rows, context);
  if (direct || bounds.rows.size === 0) return direct;
  const target = unwrapExpression(rows);
  if (target?.type !== "MemberExpression" || !bounds.rows.has(memberPropertyName(target))) {
    return null;
  }
  return directListCall(target.object, context);
}

function directListCall(rows, context) {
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

function limitFetch(init, bound, context, matches) {
  const root = bound.kind === "path" ? rootIdentifier(bound.node) : null;
  const limitVariable = root ? resolveVariable(root, context) : null;
  const fetchFunction = findContainingFunction(init);
  if (
    limitVariable?.references.some((reference) => {
      if (!reference.isWrite()) return false;
      const { identifier } = reference;
      return (
        (!reference.init && findContainingFunction(identifier) !== fetchFunction) ||
        (identifier.range[0] >= init.range[0] && identifier.range[0] < bound.node.range[0])
      );
    })
  ) {
    return false;
  }

  let value = init;
  while (value?.type === "CallExpression") {
    const callee = unwrapExpression(value.callee);
    const method = memberPropertyName(callee);
    if (method === "limit" || method === "take") return matches(value.arguments[0]);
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
      matches(value.arguments[0])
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
          return matches(property.value);
        }
      }
      return false;
    });
  }
  return false;
}

function overfetches(init, bound, context) {
  const one = (value) => value?.type === "Literal" && value.value === 1;
  return limitFetch(init, bound, context, (node) => {
    const expr = unwrapExpression(node);
    if (bound.kind === "literal") return positiveInteger(expr) === bound.value + 1;
    if (expr?.type !== "BinaryExpression" || expr.operator !== "+") return false;
    const left = unwrapExpression(expr.left);
    const right = unwrapExpression(expr.right);
    return (
      (one(left) && sameBound(right, bound, context)) ||
      (one(right) && sameBound(left, bound, context))
    );
  });
}

// A literal bound only counts when the fetch asks for exactly that many rows.
function fetchesExactly(init, bound, context) {
  return limitFetch(init, bound, context, (node) => positiveInteger(node) === bound.value);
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
          bounds: { type: "array", items: { type: "string", minLength: 1 }, uniqueItems: true },
          rowProperties: {
            type: "array",
            items: { type: "string", minLength: 1 },
            uniqueItems: true,
          },
          literalFetchSizes: { type: "boolean" },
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
    const bounds = createBounds(context.options[0] ?? {});
    const suppressed = ruleSuppression(context, "pagination-no-exact-limit-has-next");
    function check(node, name, value) {
      if (!names.has(name)) return;
      const comparison = exactLimitComparison(value, bounds);
      if (!comparison || suppressed(node)) return;
      const call = fetchedListCall(comparison.rows, context, bounds);
      if (!call || overfetches(call, comparison.limit, context)) return;
      if (comparison.limit.kind === "literal" && !fetchesExactly(call, comparison.limit, context)) {
        return;
      }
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
