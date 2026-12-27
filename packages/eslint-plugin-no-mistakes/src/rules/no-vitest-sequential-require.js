"use strict";
const { VI_MODULES } = require("./test-modules");

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { requireResolution, requireSource } = require("./async-target-sources");
const { literalString, patternExport } = require("./ast-property-name");
const { isUnresolved, moduleLoad } = require("./module-load");
const {
  bindingRoot,
  constInit,
  hasLaterWrite,
  isModuleExecutionScope,
  isUnshadowedNamespace,
  patternTests,
  staticName,
} = require("./no-vitest-sequential-ast");
const { resolveVariable } = require("./test-no-shared-state-aliases");

const TEST_NAMES = new Set(["test", "it", "describe"]);

function reassignedVitestRequire(callee, context, seen = new Set()) {
  const root = bindingRoot(callee);
  if (!root) return false;
  const variable = resolveVariable(root, context);
  if (!variable || variable.defs.length !== 1 || seen.has(variable)) return false;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return false;
  const init = unwrapExpression(def.node.init);
  if (def.node.parent?.kind === "const" && def.node.init) {
    if (!isModuleExecutionScope(variable.scope?.variableScope)) return false;
    seen.add(variable);
    return reassignedVitestRequire(def.node.init, context, seen);
  }
  if (!hasLaterWrite(variable)) return false;
  const loaded = init?.type === "MemberExpression" ? unwrapExpression(init.object) : init;
  const member =
    init?.type === "MemberExpression" ? staticName(init.property, init.computed) : null;
  if (init?.type === "MemberExpression" && member === null) return false;
  return (
    VI_MODULES.has(requireSource(loaded, context)) && (member === null || TEST_NAMES.has(member))
  );
}

function reassignedDestructuredRunner(root, context, namespaces, seen = new Set()) {
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (
    def?.type !== "Variable" ||
    seen.has(variable) ||
    !isModuleExecutionScope(variable.scope?.variableScope)
  )
    return false;
  if (def.node?.id?.type === "Identifier" && def.node.parent?.kind === "const" && def.node.init) {
    seen.add(variable);
    return reassignedDestructuredRunner(bindingRoot(def.node.init), context, namespaces, seen);
  }
  if (def.node?.id?.type !== "ObjectPattern") return false;
  const selected = patternTests(def.node.id).some(
    (entry) => !entry.dynamic && entry.local.name === root.name,
  );
  if (!selected) return false;
  const init = unwrapExpression(def.node.init);
  if (
    hasLaterWrite(variable) &&
    (VI_MODULES.has(requireSource(init, context)) ||
      (init?.type === "Identifier" && isUnshadowedNamespace(init, context, namespaces)))
  )
    return true;
  return (
    def.node?.parent?.kind === "const" &&
    init?.type === "Identifier" &&
    reassignedVitestRequire(init, context)
  );
}

function dynamicLetRequire(root, context) {
  const variable = resolveVariable(root, context);
  if (!variable || variable.defs.length !== 1) return false;
  const def = variable.defs[0];
  return (
    def.type === "Variable" &&
    def.parent?.kind !== "const" &&
    def.node?.id?.type === "Identifier" &&
    requireResolution(unwrapSequence(def.node.init), context)?.source === null
  );
}

function unstableBinding(root, context, namespaces, seen = new Set()) {
  if (!root) return false;
  if (
    reassignedVitestRequire(root, context) ||
    dynamicLetRequire(root, context) ||
    reassignedDestructuredRunner(root, context, namespaces)
  ) {
    return true;
  }
  const init = unwrapExpression(constInit(root, context, seen));
  if (!init) return false;
  const value = unwrapSequence(init);
  if (value !== init && isUnresolved(moduleLoad(value, context))) return true;
  if (
    value?.type === "CallExpression" &&
    isUnresolved(moduleLoad(unwrapSequence(value.callee), context))
  ) {
    return true;
  }
  return unstableBinding(bindingRoot(value), context, namespaces, seen);
}

function unknownComputedExport(root, context) {
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable") return false;
  const init = unwrapExpression(def.node?.init);
  if (init?.type === "MemberExpression" && init.computed && def.node.id?.type === "Identifier") {
    const loaded = moduleLoad(init.object, context);
    return (
      VI_MODULES.has(loaded?.source) &&
      loaded.exportName === "*" &&
      staticName(init.property, true) === null
    );
  }
  if (def.node?.id?.type !== "ObjectPattern") return false;
  const loaded = moduleLoad(def.node.init, context);
  if (!VI_MODULES.has(loaded?.source) || loaded.exportName !== "*") return false;
  return patternExport(def.node.id, root.name) === null;
}

function forwardedCallee(node) {
  let current = unwrapSequence(node);
  while (current) {
    if (current.type === "CallExpression") {
      const callee = unwrapSequence(current.callee);
      const built =
        callee?.type === "MemberExpression" ? staticName(callee.property, callee.computed) : null;
      if (built !== "each") return null;
      current = callee;
      continue;
    }
    if (current.type !== "MemberExpression") return current;
    const name = staticName(current.property, current.computed);
    if (name !== "call" && name !== "apply") return current;
    current = unwrapSequence(current.object);
  }
  return current;
}

function recordNamespaceAlias(declaration, state, context, moduleScope, writtenLater) {
  const init = unwrapExpression(declaration?.init);
  const id = declaration?.id;
  if (
    declaration?.parent?.kind !== "const" ||
    init?.type !== "Identifier" ||
    id?.type !== "Identifier"
  ) {
    return false;
  }
  if (!state.namespaces.has(init.name) || !moduleScope(id, context) || writtenLater(id, context)) {
    return false;
  }
  state.namespaces.add(id.name);
  return true;
}

function importEqualsNamespace(root, context) {
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  const node = def?.node;
  if (node?.type !== "TSImportEqualsDeclaration" || node.importKind === "type") return false;
  const reference = node.moduleReference;
  return (
    reference?.type === "TSExternalModuleReference" &&
    VI_MODULES.has(literalString(reference.expression))
  );
}

function rejectedRunner(root, context, namespaces) {
  return (
    importEqualsNamespace(root, context) ||
    reassignedDestructuredRunner(root, context, namespaces) ||
    renamedNonRunner(root, context) ||
    reassignedVitestRequire(root, context) ||
    unknownComputedExport(root, context)
  );
}

function renamedNonRunner(root, context) {
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable" || def.node?.id?.type !== "ObjectPattern") return false;
  const loaded = moduleLoad(def.node.init, context);
  if (!VI_MODULES.has(loaded?.source) || loaded.exportName !== "*") return false;
  const exported = patternExport(def.node.id, root.name);
  return exported !== null && !TEST_NAMES.has(exported);
}

module.exports = {
  forwardedCallee,
  reassignedDestructuredRunner,
  reassignedVitestRequire,
  recordNamespaceAlias,
  rejectedRunner,
  renamedNonRunner,
  unstableBinding,
};
