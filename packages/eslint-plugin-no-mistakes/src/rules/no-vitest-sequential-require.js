"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");
const { requireResolution, requireSource } = require("./async-target-sources");
const { literalString, patternExport } = require("./ast-property-name");
const { isUnresolved, moduleLoad } = require("./module-load");
const { resolveVariable } = require("./test-no-shared-state-aliases");

const TEST_NAMES = new Set(["test", "it", "describe"]);

function loads() {
  return require("./no-vitest-sequential-loads");
}

function reassignedVitestRequire(callee, context, seen = new Set()) {
  const { bindingRoot, hasLaterWrite, staticName } = loads();
  const root = bindingRoot(callee);
  if (!root) return false;
  const variable = resolveVariable(root, context);
  if (!variable || variable.defs.length !== 1 || seen.has(variable)) return false;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return false;
  const init = unwrapExpression(def.node.init);
  if (def.node.parent?.kind === "const" && def.node.init) {
    seen.add(variable);
    return reassignedVitestRequire(def.node.init, context, seen);
  }
  if (!hasLaterWrite(variable)) return false;
  const loaded = init?.type === "MemberExpression" ? unwrapExpression(init.object) : init;
  const member =
    init?.type === "MemberExpression" ? staticName(init.property, init.computed) : null;
  if (init?.type === "MemberExpression" && member === null) return false;
  return requireSource(loaded, context) === "vitest" && (member === null || TEST_NAMES.has(member));
}

function reassignedDestructuredRunner(root, context, seen = new Set()) {
  const { bindingRoot, hasLaterWrite, patternTests } = loads();
  if (root?.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (!def || seen.has(variable) || def.type !== "Variable") return false;
  if (def.node?.id?.type === "Identifier" && def.node.parent?.kind === "const" && def.node.init) {
    seen.add(variable);
    return reassignedDestructuredRunner(bindingRoot(def.node.init), context, seen);
  }
  if (def.node?.id?.type !== "ObjectPattern") return false;
  const selected = patternTests(def.node.id).some(
    (entry) => !entry.dynamic && entry.local.name === root.name,
  );
  if (!selected) return false;
  if (hasLaterWrite(variable) && requireSource(def.node.init, context) === "vitest") return true;
  const init = unwrapExpression(def.node.init);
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

function unstableBinding(root, context, seen = new Set()) {
  if (!root) return false;
  if (
    reassignedVitestRequire(root, context) ||
    dynamicLetRequire(root, context) ||
    reassignedDestructuredRunner(root, context)
  ) {
    return true;
  }
  const init = unwrapExpression(stableConstInitializer(root, context, seen));
  if (!init) return false;
  const value = unwrapSequence(init);
  if (value !== init && isUnresolved(moduleLoad(value, context))) return true;
  return unstableBinding(loads().bindingRoot(value), context, seen);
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
      loaded?.source === "vitest" &&
      loaded.exportName === "*" &&
      loads().staticName(init.property, true) === null
    );
  }
  if (def.node?.id?.type !== "ObjectPattern") return false;
  const loaded = moduleLoad(def.node.init, context);
  if (loaded?.source !== "vitest" || loaded.exportName !== "*") return false;
  return patternExport(def.node.id, root.name) === null;
}

function forwardedCallee(node) {
  const { staticName } = loads();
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

function namespaceVariable(def, variable, context, namespaces, seen = new Set()) {
  if (def?.type === "ImportBinding") {
    return loads().isUnshadowedNamespace(def.node.local, context, namespaces);
  }
  if (def?.type !== "Variable" || def.node?.id?.type !== "Identifier") return false;
  if (seen.has(variable) || loads().hasLaterWrite(variable)) return false;
  seen.add(variable);
  if (requireSource(def.node.init, context) === "vitest") return true;
  const init = unwrapExpression(def.node.init);
  if (def.node.parent?.kind !== "const" || init?.type !== "Identifier") return false;
  if (!namespaces.has(init.name)) return false;
  const next = resolveVariable(init, context);
  const nextDef = next?.defs.length === 1 ? next.defs[0] : null;
  return Boolean(nextDef && namespaceVariable(nextDef, next, context, namespaces, seen));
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
    literalString(reference.expression) === "vitest"
  );
}

function rejectedRunner(root, context) {
  return (
    importEqualsNamespace(root, context) ||
    reassignedDestructuredRunner(root, context) ||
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
  if (loaded?.source !== "vitest" || loaded.exportName !== "*") return false;
  const exported = patternExport(def.node.id, root.name);
  return exported !== null && !TEST_NAMES.has(exported);
}

function unresolvedSequentialLoad(node, context, seen = new Set()) {
  let current = unwrapSequence(node);
  while (current?.type === "MemberExpression" || current?.type === "CallExpression") {
    if (current.type === "MemberExpression") {
      current = unwrapSequence(current.object);
    } else {
      const load = moduleLoad(current, context);
      if (load) return isUnresolved(load);
      current = unwrapSequence(current.callee);
    }
  }
  if (isUnresolved(moduleLoad(current, context))) return true;
  if (current?.type !== "Identifier") return false;
  const variable = resolveVariable(current, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (
    !def ||
    seen.has(variable) ||
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    !def.node?.init
  ) {
    return false;
  }
  seen.add(variable);
  return unresolvedSequentialLoad(def.node.init, context, seen);
}

module.exports = {
  forwardedCallee,
  namespaceVariable,
  reassignedDestructuredRunner,
  reassignedVitestRequire,
  recordNamespaceAlias,
  rejectedRunner,
  renamedNonRunner,
  unresolvedSequentialLoad,
  unstableBinding,
};
