"use strict";

const { policy, list, text, key, unwrap, globalName } = require("./local-policy");

function isFunction(node) {
  return (
    node.type === "FunctionDeclaration" ||
    node.type === "FunctionExpression" ||
    node.type === "ArrowFunctionExpression"
  );
}

function functionName(context, node) {
  const parent = node.parent;
  if (parent.type === "VariableDeclarator") return parent.id.name;
  if (["Property", "MethodDefinition", "PropertyDefinition"].includes(parent.type))
    return key(context, parent);
  return node.id?.name;
}

function method(context, node, names) {
  if (node.type !== "CallExpression") return null;
  const callee = unwrap(node.callee);
  return callee.type === "MemberExpression" && names.includes(key(context, callee)) ? callee : null;
}

module.exports = policy(
  "no-eager-promise-fanout",
  "Await each item in a serial loop.",
  { functions: list(text), combinators: list(text), methods: list(text) },
  ["functions"],
  (context, options, report) => {
    const methods = options.methods ?? ["map", "flatMap", "forEach"];
    const combinators = options.combinators ?? ["all", "allSettled", "any", "race"];
    return {
      CallExpression(node) {
        if (!method(context, node, methods)) return;
        let aggregate = false;
        let child = node;
        for (let parent = node.parent; parent; child = parent, parent = parent.parent) {
          if (isFunction(parent)) {
            if (options.functions.includes(functionName(context, parent))) {
              if (aggregate) report(node);
              return;
            }
            const invocation = parent.parent;
            if (
              invocation.type !== "CallExpression" ||
              (invocation.callee !== parent &&
                !(method(context, invocation, methods) && invocation.arguments[0] === parent))
            )
              return;
          }
          const member = method(context, parent, combinators);
          if (
            member &&
            parent.arguments.includes(child) &&
            globalName(context, unwrap(member.object), "Promise")
          )
            aggregate = true;
        }
      },
    };
  },
);
