"use strict";

const { unwrapExpression } = require("./async-ast");
const { importFact } = require("./import-resolution");

const importSelectorSchema = {
  type: "object",
  properties: {
    source: { type: "string", minLength: 1 },
    imported: { type: "string", minLength: 1 },
  },
  required: ["source", "imported"],
  additionalProperties: false,
};

function resolveImportedValue(expression, context) {
  const node = unwrapExpression(expression);
  if (!node || node.type === "SequenceExpression") return null;
  const fact = importFact(node, context);
  if (!fact || fact.typeOnly) return null;
  if (fact.unresolved) return { unresolved: true };
  if (fact.nested) return null;
  if (fact.kind === "default") {
    const names = fact.local ? [fact.local, "default"] : ["default"];
    return { source: fact.module, imported: "default", names };
  }
  if (fact.kind === "named" && fact.imported) {
    return { source: fact.module, imported: fact.imported, names: [fact.imported] };
  }
  if (fact.kind === "namespace" && fact.commonjs) {
    return { source: fact.module, imported: "default" };
  }
  return null;
}

function matchesRuntimeImport(expression, selector, context) {
  const resolved = resolveImportedValue(expression, context);
  return Boolean(
    resolved &&
    !resolved.unresolved &&
    resolved.source === selector.source &&
    resolved.imported === selector.imported,
  );
}

module.exports = { importSelectorSchema, matchesRuntimeImport, resolveImportedValue };
