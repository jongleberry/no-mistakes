"use strict";

const registrationPackages = {
  type: "array",
  items: { type: "string", minLength: 1 },
  uniqueItems: true,
};

function registrationSchema(properties = {}) {
  return [
    {
      type: "object",
      additionalProperties: false,
      properties: { registrationPackages, ...properties },
    },
  ];
}

function registrationModules(context) {
  return new Set(context.options[0]?.registrationPackages ?? ["@playwright/test"]);
}

const { resolveVariable, staticImportSource } = require("./async-target-bindings");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const bindings = new WeakMap();

function imported(node, name, context, configuredOnly = false) {
  if (context.options[0]?.registrationPackages) {
    if (!bindings.has(context)) {
      bindings.set(
        context,
        createBrowserBindings(context, registrationModules(context), { assertions: true }),
      );
    }
    if (bindings.get(context).resolveRegistrar(node)?.kind === name) return true;
    if (name === "test" || configuredOnly) return false;
  }
  if (node?.type !== "Identifier") return false;
  const def = resolveVariable(node, context)?.defs[0];
  return (
    staticImportSource(def) === "@playwright/test" &&
    def.node.type === "ImportSpecifier" &&
    def.node.imported.name === name
  );
}

module.exports = { imported, registrationModules, registrationSchema };
