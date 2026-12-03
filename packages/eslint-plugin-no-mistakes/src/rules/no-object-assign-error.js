"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveRuntimeVariable,
  stableConstInitializer,
} = require("./async-target-bindings");

function builtinOwner(member, owner, property, context) {
  const object = unwrapExpression(member?.object);
  return (
    member?.type === "MemberExpression" &&
    memberPropertyName(member) === property &&
    object?.type === "Identifier" &&
    object.name === owner &&
    !resolveRuntimeVariable(object, context)
  );
}

module.exports = rule(
  {
    type: "problem",
    docs: { description: "use typed error fields instead of Object.assign", recommended: false },
    schema: [
      {
        type: "object",
        properties: {
          constructors: {
            type: "array",
            items: { type: "string", minLength: 1 },
            uniqueItems: true,
          },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      assign:
        "Define an Error subclass with explicit typed fields instead of adding properties with Object.assign.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, "no-object-assign-error");
    const constructors = new Set(context.options[0]?.constructors);
    function constructsError(node) {
      const value = unwrapExpression(node);
      if (value?.type !== "NewExpression" && value?.type !== "CallExpression") return false;
      const callee = unwrapExpression(value.callee);
      const name = callee?.type === "Identifier" ? callee.name : memberPropertyName(callee);
      return typeof name === "string" && (name.endsWith("Error") || constructors.has(name));
    }
    function isErrorTarget(node) {
      const target = unwrapExpression(node);
      return (
        constructsError(target) ||
        constructsError(stableConstInitializer(target, context, new Set()))
      );
    }
    return {
      CallExpression(node) {
        if (
          node.arguments.length < 2 ||
          !builtinOwner(unwrapExpression(node.callee), "Object", "assign", context) ||
          !isErrorTarget(node.arguments[0]) ||
          suppressed(node)
        )
          return;
        context.report({ node, messageId: "assign" });
      },
    };
  },
);
