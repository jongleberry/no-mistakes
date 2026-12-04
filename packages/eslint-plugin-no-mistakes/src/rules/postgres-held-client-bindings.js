"use strict";

const { unwrapExpression } = require("./async-ast");
const { literalString } = require("./ast-property-name");
const { resolveRuntimeVariable, resolveVariable } = require("./async-target-bindings");

function writtenBesides(variable, identifier) {
  if (!variable) return false;
  return variable.references.some(
    (reference) => reference.isWrite() && !reference.init && reference.identifier !== identifier,
  );
}

function importBindingSource(definition) {
  if (definition?.type !== "ImportBinding") return null;
  const node = definition.node;
  if (node?.type === "TSImportEqualsDeclaration") {
    const reference = node.moduleReference;
    const source =
      reference?.type === "TSExternalModuleReference"
        ? literalString(unwrapExpression(reference.expression))
        : null;
    return source ? { module: source, name: node.id?.name, namespace: true } : null;
  }
  const source = definition.parent?.source?.value;
  if (typeof source !== "string") return null;
  if (node.type === "ImportNamespaceSpecifier") {
    return { module: source, name: node.local?.name, namespace: true };
  }
  if (node.type === "ImportDefaultSpecifier") {
    return { module: source, name: "default", namespace: false, defaultImport: true };
  }
  const imported = node.imported;
  const name =
    imported?.type === "Identifier"
      ? imported.name
      : imported?.value != null
        ? String(imported.value)
        : node.local?.name;
  return name ? { module: source, name: String(name) } : null;
}

function typeModule(typeNode, context, seen = new Set()) {
  if (typeNode?.type !== "TSTypeReference" || seen.has(typeNode)) return null;
  seen.add(typeNode);
  const nameNode = typeNode.typeName;
  if (nameNode?.type === "Identifier") {
    const variable = resolveVariable(nameNode, context);
    const definition = variable?.defs.find((item) => item.type === "ImportBinding");
    const imported = importBindingSource(definition);
    if (imported && !imported.namespace) return { module: imported.module, name: imported.name };
    const alias = variable?.defs.find((item) => item.type === "Type");
    const aliasType =
      alias?.node?.type === "TSTypeAliasDeclaration" ? alias.node.typeAnnotation : null;
    return aliasType ? typeModule(aliasType, context, seen) : null;
  }
  if (
    nameNode?.type === "TSQualifiedName" &&
    nameNode.left?.type === "Identifier" &&
    nameNode.right?.type === "Identifier"
  ) {
    const variable = resolveVariable(nameNode.left, context);
    const imported = importBindingSource(
      variable?.defs.find((item) => item.type === "ImportBinding"),
    );
    return imported ? { module: imported.module, name: nameNode.right.name } : null;
  }
  return null;
}

function annotationKind(identifier, context, env) {
  const type = typeModule(identifier?.typeAnnotation?.typeAnnotation, context);
  if (!type) return null;
  if (env.pgModules.has(type.module)) {
    if (type.name === "Pool") return { kind: "pool" };
    if (type.name === "PoolClient" || type.name === "Client") return { kind: "postgres-client" };
    return { kind: "postgres" };
  }
  if (env.externalModules.has(type.module)) {
    return { kind: "external", module: type.module, name: type.name };
  }
  return { kind: "other" };
}

function adoptPool(kind, variable, name) {
  if (kind?.kind === "pool" && !kind.variable) {
    return { kind: "pool", variable, key: kind.key ?? variable, name };
  }
  return kind;
}

function isConcrete(kind) {
  return Boolean(kind && kind.kind !== "unknown");
}

function unboundGlobal(node, context, name) {
  if (node?.type !== "Identifier" || node.name !== name) return false;
  const variable = resolveRuntimeVariable(node, context);
  if (!variable || variable.defs.length === 0) return true;
  return variable.defs.every((definition) => definition.type === "ImplicitGlobalVariable");
}

function globalFetch(node, context) {
  return unboundGlobal(node, context, "fetch");
}

module.exports = {
  adoptPool,
  annotationKind,
  globalFetch,
  importBindingSource,
  isConcrete,
  typeModule,
  unboundGlobal,
  writtenBesides,
};
