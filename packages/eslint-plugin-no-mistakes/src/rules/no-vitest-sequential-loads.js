"use strict";
const { VI_MODULES } = require("./test-modules");

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { requireResolution } = require("./async-target-sources");
const { literalString, logicalCall } = require("./logical-call");
const { recordNamespaceAlias, unstableBinding } = require("./no-vitest-sequential-require");
const {
  bindingRoot,
  hasLaterWrite,
  isUnshadowedNamespace,
  moduleScope,
  patternTests,
  staticName,
} = require("./no-vitest-sequential-ast");
const { unresolvedSequentialLoad } = require("./no-vitest-sequential-unresolved-load");
const { resolveVariable } = require("./test-no-shared-state-aliases");

const TEST_NAMES = new Set(["test", "it", "describe"]);

function hasSequentialOption(node) {
  // Opaque forwarding must not erase options already visible to the legacy check.
  const args =
    node.type === "CallExpression"
      ? (logicalCall(node)?.arguments ?? node.arguments)
      : node.arguments;
  return (args || []).slice(1).some((argument) => {
    const value = unwrapSequence(argument);
    return (
      value?.type === "ObjectExpression" &&
      value.properties.some((property) => {
        if (property.type !== "Property") return false;
        const key = staticName(property.key, property.computed);
        const option = unwrapExpression(property.value);
        return key === "sequential" && option?.type === "Literal" && option.value === true;
      })
    );
  });
}

function importedName(specifier) {
  const imported = specifier.imported;
  return imported.type === "Literal" ? String(imported.value) : imported.name;
}

function recordVitestImport(node, state) {
  if (!VI_MODULES.has(node.source?.value) || node.importKind === "type") return;
  state.usesVitest = true;
  for (const specifier of node.specifiers) {
    if (specifier.importKind === "type") continue;
    if (
      specifier.type === "ImportNamespaceSpecifier" ||
      specifier.type === "ImportDefaultSpecifier" ||
      (specifier.type === "ImportSpecifier" && importedName(specifier) === "default")
    ) {
      state.namespaces.add(specifier.local.name);
    }
    if (specifier.type === "ImportSpecifier" && TEST_NAMES.has(importedName(specifier))) {
      state.roots.add(specifier.local.name);
    }
  }
}

function recordImportEquals(node, state) {
  if (node?.importKind === "type" || node.moduleReference?.type !== "TSExternalModuleReference") {
    return;
  }
  const source = literalString(node.moduleReference.expression);
  if (!VI_MODULES.has(source)) return;
  state.usesVitest = true;
  state.namespaces.add(node.id.name);
}

function writtenLater(identifier, context) {
  const variable = resolveVariable(identifier, context);
  return Boolean(variable && hasLaterWrite(variable));
}

function recordRequire(declaration, state, context) {
  if (recordNamespaceAlias(declaration, state, context, moduleScope, writtenLater)) return;
  const init = unwrapExpression(declaration?.init);
  const member =
    init?.type === "MemberExpression" ? staticName(init.property, init.computed) : null;
  const resolution = requireResolution(
    member ? unwrapExpression(init.object) : declaration?.init,
    context,
  );
  if (!resolution || (resolution.source !== null && !VI_MODULES.has(resolution.source))) return;
  state.usesVitest = true;
  // A non-static require is judged later as unanalyzable, not as a runner.
  if (resolution.source === null) return;
  if (member) {
    if (
      TEST_NAMES.has(member) &&
      declaration.id?.type === "Identifier" &&
      moduleScope(declaration.id, context) &&
      !writtenLater(declaration.id, context)
    ) {
      state.roots.add(declaration.id.name);
    }
    return;
  }
  if (declaration.id?.type === "Identifier") {
    state.namespaces.add(declaration.id.name);
    return;
  }
  for (const entry of patternTests(declaration.id)) {
    if (entry.dynamic || !moduleScope(entry.local, context) || writtenLater(entry.local, context)) {
      continue;
    }
    state.roots.add(entry.local.name);
  }
}

function unresolvedSequential(callee, context, namespaces) {
  const root = bindingRoot(callee);
  return unresolvedSequentialLoad(callee, context) || unstableBinding(root, context, namespaces);
}

function destructuredFromNamespace(init, context, namespaces) {
  const value = unwrapExpression(init);
  return value?.type === "Identifier" && isUnshadowedNamespace(value, context, namespaces);
}

module.exports = {
  destructuredFromNamespace,
  hasSequentialOption,
  recordImportEquals,
  recordRequire,
  recordVitestImport,
  unresolvedSequential,
};
