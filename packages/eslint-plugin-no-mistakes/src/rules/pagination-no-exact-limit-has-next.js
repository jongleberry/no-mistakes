"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { findContainingFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName, resolveVariable } = require("./async-target-bindings");
const {
  coversPath,
  createBounds,
  memberWrites,
  positiveInteger,
  rootIdentifier,
  sameBound,
  staticPath,
} = require("./pagination-bounds");
const { fetchedListCall } = require("./pagination-rows");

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

function limitFetch(init, bound, context, matches) {
  const root = bound.kind === "path" ? rootIdentifier(bound.node) : null;
  const limitVariable = root ? resolveVariable(root, context) : null;
  const fetchFunction = findContainingFunction(init);
  const between = (written) =>
    written.range[0] >= init.range[0] && written.range[0] < bound.node.range[0];
  const elsewhere = (written) => findContainingFunction(written) !== fetchFunction;
  // A write to the bound's root binding, or to a field on its path, changes the page size.
  if (
    limitVariable?.references.some(
      (reference) =>
        reference.isWrite() &&
        ((!reference.init && elsewhere(reference.identifier)) || between(reference.identifier)),
    ) ||
    memberWrites(limitVariable).some(
      ({ target }) =>
        coversPath(staticPath(target), bound.path) && (elsewhere(target) || between(target)),
    )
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

// `true` covers every checked name; a list covers only the names in it.
function unverifiedNames(option, names, key) {
  if (!Array.isArray(option)) return option ? names : new Set();
  const unknown = option.filter((name) => !names.has(name));
  if (unknown.length > 0) {
    throw new Error(
      `pagination-no-exact-limit-has-next: every ${key} entry must be in 'names': ${unknown.join(", ")}`,
    );
  }
  return new Set(option);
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
          checkUnverifiedBindings: {
            type: "array",
            items: { type: "string", minLength: 1 },
            uniqueItems: true,
          },
          checkUnverifiedLengths: {
            anyOf: [
              { type: "boolean" },
              { type: "array", items: { type: "string", minLength: 1 }, uniqueItems: true },
            ],
          },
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
    const options = context.options[0] ?? {};
    const unverified = unverifiedNames(
      options.checkUnverifiedLengths,
      names,
      "checkUnverifiedLengths",
    );
    const bindings = unverifiedNames(
      options.checkUnverifiedBindings,
      names,
      "checkUnverifiedBindings",
    );
    const bounds = createBounds({
      ...options,
      checkUnverifiedLengths: options.checkUnverifiedLengths || bindings.size > 0,
    });
    const suppressed = ruleSuppression(context, "pagination-no-exact-limit-has-next");
    function check(node, name, value, binding = false) {
      if (!names.has(name)) return;
      const comparison = exactLimitComparison(value, bounds);
      if (!comparison || suppressed(node)) return;
      const fetched = fetchedListCall(comparison.rows, context, bounds);
      const strict = unverified.has(name) || (binding && bindings.has(name));
      if (!fetched || (fetched.destructured && strict)) {
        if (strict) context.report({ node, messageId: "exactLimit" });
        return;
      }
      // A helper name alone cannot establish the size of a visible fetch.
      if (comparison.limit.kind === "helper") return;
      const { call, trimmed, size } = fetched;
      // A smaller trim size cannot reach the compared literal. A larger cap cannot add rows,
      // so it is still an exact-limit check.
      if (size !== null && comparison.limit.kind === "literal" && size < comparison.limit.value)
        return;
      if (!trimmed && overfetches(call, comparison.limit, context)) return;
      // A trimmed list is exactly the page size whether or not an extra row existed, so a
      // literal fetch of limit + 1 trimmed back to limit is as wrong as an exact fetch.
      if (
        comparison.limit.kind === "literal" &&
        !fetchesExactly(call, comparison.limit, context) &&
        !(trimmed && overfetches(call, comparison.limit, context))
      ) {
        return;
      }
      context.report({ node, messageId: "exactLimit" });
    }
    return {
      VariableDeclarator(node) {
        if (node.id.type === "Identifier") check(node, node.id.name, node.init, true);
      },
      AssignmentExpression(node) {
        if (node.operator !== "=") return;
        const name =
          node.left.type === "Identifier" ? node.left.name : memberPropertyName(node.left);
        check(node, name, node.right, node.left.type === "Identifier");
      },
      Property(node) {
        if (node.parent.type !== "ObjectExpression") return;
        const name = node.computed ? node.key.value : (node.key.name ?? node.key.value);
        check(node, name, node.value);
      },
    };
  },
);
