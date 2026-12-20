"use strict";

const { resolve } = require("node:path");
const { ruleSuppression } = require("../rule-suppression");
const { unwrap, constSegment } = require("./forbidden-member-chains-match");

const text = { type: "string", minLength: 1 };
const list = (items) => ({ type: "array", minItems: 1, items });
const object = (properties, required) => ({
  type: "object",
  additionalProperties: false,
  properties,
  required,
});

function policy(id, description, properties, required, visitors) {
  return {
    meta: {
      type: "problem",
      docs: { description, recommended: false },
      schema: [object({ ...properties, message: text }, required)],
      messages: { restricted: "{{message}}" },
    },
    create(context) {
      const options = context.options[0];
      if (!options || !required.every((name) => Array.isArray(options[name]))) return {};
      const suppressed = ruleSuppression(context, id);
      const report = (node) => {
        if (!suppressed(node))
          context.report({
            node,
            messageId: "restricted",
            data: { message: options.message ?? description },
          });
      };
      return visitors(context, options, report);
    },
  };
}

function inFile(context, file) {
  return resolve(context.cwd, context.filename) === resolve(context.cwd, file);
}

function binding(context, node) {
  for (let scope = context.sourceCode.getScope(node); scope; scope = scope.upper) {
    const variable = scope.set.get(node.name);
    if (variable) return variable;
  }
  return null;
}

function globalName(context, node, name) {
  return node.type === "Identifier" && node.name === name && !binding(context, node)?.defs.length;
}

function constant(context, node) {
  const value = unwrap(node);
  if (value.type !== "Identifier") return value;
  const def = binding(context, value)?.defs[0];
  if (def?.parent?.kind === "const" && def.node.id.type === "Identifier")
    return unwrap(def.node.init);
  return null;
}

function key(context, node) {
  const property = unwrap(node.property ?? node.key);
  if (!node.computed) return property.name ?? property.value;
  return property.type === "Literal" ? String(property.value) : constSegment(property, context);
}

function imported(def) {
  if (
    def.type !== "ImportBinding" ||
    def.parent.importKind === "type" ||
    def.node.importKind === "type"
  )
    return null;
  if (def.parent.type === "TSImportEqualsDeclaration") {
    const ref = def.parent.moduleReference;
    return ref?.type === "TSExternalModuleReference"
      ? { source: ref.expression?.value, name: "*" }
      : null;
  }
  if (!def.parent.source) return null;
  const name = def.node.imported;
  return {
    source: def.parent.source.value,
    name:
      name?.name ?? name?.value ?? (def.node.type === "ImportNamespaceSpecifier" ? "*" : "default"),
  };
}

function staticValue(node) {
  if (node?.type === "Literal") return node.value;
  if (node?.type === "TemplateLiteral" && !node.expressions.length)
    return node.quasis[0].value.cooked;
}

module.exports = {
  staticValue,
  policy,
  list,
  text,
  object,
  inFile,
  binding,
  globalName,
  constant,
  key,
  imported,
  unwrap,
};
