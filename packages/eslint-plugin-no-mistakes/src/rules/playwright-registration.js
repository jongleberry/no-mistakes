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
  if (!node) return false;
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
  if (node.type !== "Identifier") return false;
  const def = resolveVariable(node, context)?.defs[0];
  return (
    staticImportSource(def) === "@playwright/test" &&
    def.node.type === "ImportSpecifier" &&
    def.node.imported.name === name
  );
}

function assertionKind(expect, page, context) {
  if (imported(expect.callee, "expect", context)) return "direct";
  const modifier = expect.callee;
  if (
    !context.options[0]?.registrationPackages ||
    modifier.type !== "MemberExpression" ||
    modifier.computed ||
    modifier.optional ||
    !imported(modifier.object, "expect", context, true)
  )
    return null;
  if (modifier.property.name === "soft") return "soft";
  if (modifier.property.name !== "poll") return null;
  const callback = expect.arguments[0];
  if (callback?.type !== "ArrowFunctionExpression" || callback.params.length) return null;
  const read = callback.body;
  if (read.type !== "CallExpression" || read.optional || read.arguments.length) return null;
  const method = read.callee;
  // A direct URL read has no actions, but polling its scalar result is not web-first.
  return method.type === "MemberExpression" &&
    !method.computed &&
    !method.optional &&
    method.property.name === "url" &&
    method.object.type === "Identifier" &&
    resolveVariable(method.object, context) === page
    ? "poll"
    : null;
}

module.exports = { assertionKind, imported, registrationModules, registrationSchema };
