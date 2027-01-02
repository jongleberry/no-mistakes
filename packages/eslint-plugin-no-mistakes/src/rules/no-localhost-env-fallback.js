"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { isProcessSpecifier } = require("./argv-main-fragments");
const { unwrapExpression } = require("./async-ast");
const { resolveRuntimeVariable } = require("./async-target-bindings");
const { literalString, memberPropertyName, propertyName } = require("./ast-property-name");

const loopback = /^(?:https?:\/\/)?(?:localhost|127\.0\.0\.1|\[::1\])(?::\d+)?(?:[/?#]|$)/i;

// Only * is special. Consume interior fragments in order without regex backtracking.
function matches(name, pattern) {
  const parts = pattern.split("*");
  if (parts.length === 1) return name === pattern;
  const prefix = parts.shift();
  const suffix = parts.pop();
  if (!name.startsWith(prefix) || !name.endsWith(suffix)) return false;
  let offset = prefix.length;
  for (const part of parts) {
    const index = name.indexOf(part, offset);
    if (index < 0) return false;
    offset = index + part.length;
  }
  return offset <= name.length - suffix.length;
}

function processBinding(node, context) {
  const variable = resolveRuntimeVariable(node, context);
  if (!variable) return node.name === "process" ? "process" : null;
  const def = variable.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "ImportBinding" || !isProcessSpecifier(def.parent?.source)) return null;
  const specifier = def.node;
  if (["ImportDefaultSpecifier", "ImportNamespaceSpecifier"].includes(specifier.type))
    return "process";
  if (specifier.type === "ImportSpecifier" && propertyName(specifier.imported) === "env")
    return "env";
  return null;
}

function environment(node, context) {
  const member = unwrapExpression(node);
  if (member?.type === "Identifier") return processBinding(member, context) === "env";
  if (memberPropertyName(member) !== "env") return false;
  const root = unwrapExpression(member.object);
  if (root.type === "MetaProperty")
    return root.meta.name === "import" && root.property.name === "meta";
  return root.type === "Identifier" && processBinding(root, context) === "process";
}

module.exports = {
  meta: {
    type: "problem",
    docs: {
      description: "Prevent public origins from defaulting to loopback addresses",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        properties: {
          names: { type: "array", items: { type: "string", minLength: 1 } },
          message: { type: "string", minLength: 1 },
        },
        additionalProperties: false,
      },
    ],
    hasSuggestions: true,
    messages: {
      fallback: "{{message}}",
      remove: "Remove the loopback default and validate {{name}} at startup.",
    },
  },
  create(context) {
    const { names = [], message } = context.options[0] ?? {};
    if (!names.length) return {};
    const suppressed = ruleSuppression(context, "no-localhost-env-fallback");
    const configured = (name) => name && names.some((pattern) => matches(name, pattern));

    function link(node) {
      const current = unwrapExpression(node);
      if (current.type === "LogicalExpression" && current.operator !== "&&") {
        return link(current.left) || link(current.right);
      }
      const name = memberPropertyName(current);
      return configured(name) && environment(current.object, context) ? name : null;
    }

    function report(node, name) {
      if (!name || suppressed(node)) return;
      context.report({
        node,
        messageId: "fallback",
        data: {
          message:
            message ??
            `A missing ${name} can send users to their own machine. Remove the loopback default and validate ${name} at startup.`,
        },
        suggest: [
          {
            messageId: "remove",
            data: { name },
            fix(fixer) {
              const left = context.sourceCode.getText(node.left);
              return fixer.replaceText(
                node,
                node.type === "LogicalExpression" ? `(${left})` : left,
              );
            },
          },
        ],
      });
    }

    return {
      LogicalExpression(node) {
        if (node.operator !== "&&" && loopback.test(literalString(node.right)))
          report(node, link(node.left));
      },
      VariableDeclarator({ id, init }) {
        if (id.type !== "ObjectPattern" || !environment(init, context)) return;
        for (const property of id.properties) {
          const value = property.value;
          if (value?.type !== "AssignmentPattern" || !loopback.test(literalString(value.right)))
            continue;
          const name = property.computed ? literalString(property.key) : propertyName(property.key);
          if (configured(name)) report(value, name);
        }
      },
    };
  },
};
