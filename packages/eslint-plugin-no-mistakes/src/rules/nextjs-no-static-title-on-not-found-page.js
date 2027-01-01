"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { unwrapExpression } = require("./async-ast");
const { resolveRuntimeVariable } = require("./async-target-bindings");
const { literalString, propertyName } = require("./ast-property-name");
const { directImport } = require("./direct-import");

function staticTitle(value, context, helpers) {
  let object = unwrapExpression(value);
  if (object?.type === "CallExpression") {
    const callee = unwrapExpression(object.callee);
    if (callee.type !== "Identifier" || !helpers.includes(callee.name)) return null;
    const def = resolveRuntimeVariable(callee, context)?.defs[0];
    if (def?.type !== "ImportBinding") return null;
    object = unwrapExpression(object.arguments[0]);
  }
  if (object?.type !== "ObjectExpression") return null;
  // A later spread or computed key could replace an earlier title.
  for (let i = object.properties.length - 1; i >= 0; i--) {
    const prop = object.properties[i];
    if (prop.type !== "Property") return null;
    const key = prop.computed ? literalString(prop.key) : propertyName(prop.key);
    if (key === null) return null;
    if (key === "title") return literalString(prop.value);
  }
  return null;
}

function localDefinition(id, context) {
  return resolveRuntimeVariable(id, context)?.defs[0]?.node;
}

function pageFunction(value, context) {
  const target = unwrapExpression(value);
  if (target.type !== "Identifier") return target;
  const def = localDefinition(target, context);
  return def?.type === "VariableDeclarator" && def.id.type === "Identifier"
    ? unwrapExpression(def.init)
    : def;
}

function routeExports(program, context) {
  let metadata;
  let page;
  for (const statement of program.body) {
    if (statement.type === "ExportDefaultDeclaration")
      page = pageFunction(statement.declaration, context);
    if (
      statement.type !== "ExportNamedDeclaration" ||
      statement.source ||
      statement.exportKind === "type"
    )
      continue;
    if (statement.declaration?.kind === "const")
      metadata =
        statement.declaration.declarations.find((item) => item.id.name === "metadata") ?? metadata;
    for (const spec of statement.specifiers) {
      if (spec.exportKind === "type") continue;
      const name = propertyName(spec.exported);
      if (name === "default") page = pageFunction(spec.local, context);
      if (name === "metadata") {
        const def = localDefinition(spec.local, context);
        if (
          def?.type === "VariableDeclarator" &&
          def.parent.kind === "const" &&
          def.id.type === "Identifier"
        )
          metadata = def;
      }
    }
  }
  return { page, metadata };
}

module.exports = {
  meta: {
    type: "problem",
    docs: {
      description: "Keep static page titles out of Next.js notFound responses",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          helpers: { type: "array", items: { type: "string" } },
          publicTitle: { type: "string" },
        },
      },
    ],
    messages: {
      exposed:
        "A static title can appear on the 404 response. Use generateMetadata, repeat the page's access check and return {} when it fails.",
    },
  },
  create(context) {
    if (!/(?:^|[/\\])app[/\\](?:.*[/\\])?page\.[jt]sx?$/.test(context.filename)) return {};
    const { helpers = [], publicTitle } = context.options[0] ?? {};
    const suppressed = ruleSuppression(context, "nextjs-no-static-title-on-not-found-page");
    let page;
    let metadata;
    let gated = false;
    return {
      Program(node) {
        const route = routeExports(node, context);
        page = route.page;
        if (!page || !route.metadata) return;
        const title = staticTitle(route.metadata.init, context, helpers);
        if (title && title !== publicTitle) metadata = route.metadata.id;
      },
      CallExpression(node) {
        if (
          !metadata ||
          gated ||
          directImport(node.callee, context, "next/navigation") !== "notFound"
        )
          return;
        const owner = context.sourceCode
          .getAncestors(node)
          .reverse()
          .find((parent) =>
            [
              "FunctionDeclaration",
              "FunctionExpression",
              "ArrowFunctionExpression",
              "PropertyDefinition",
            ].includes(parent.type),
          );
        if (owner === page) gated = true;
      },
      "Program:exit"() {
        if (gated && metadata && !suppressed(metadata))
          context.report({ node: metadata, messageId: "exposed" });
      },
    };
  },
};
