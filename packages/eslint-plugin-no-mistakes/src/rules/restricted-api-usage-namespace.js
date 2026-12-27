"use strict";

const { memberPropertyName, resolveVariable } = require("./async-target-bindings");
const { reexportVisitor } = require("./restricted-api-usage-declarations");
const { specifierValue } = require("./restricted-api-usage-sources");
const {
  insideImportEquals,
  isReference,
  isTypePosition,
  isWriteTarget,
  matches,
  namespaceBinding,
  patternKey,
  patternLocal,
  resultDiscarded,
  unwrapValueForwarding,
} = require("./restricted-api-usage-namespace-helpers");

function namespaceVisitors({
  context,
  targets,
  report,
  bindings,
  suppressed,
  includeTypeImports = false,
  foldConstants = false,
  reportComputed,
}) {
  const hasImportTargets = targets.some((t) => t.imported || t.matchesSource);
  const bindingOf = (expr, allowTypeOnly = false) =>
    namespaceBinding(expr, context, bindings, {
      includeTypeImports,
      allowTypeOnly,
      foldConstants,
    });
  const remember = (id, source, name, typeOnly = false) =>
    bindings.set(resolveVariable(id, context), { source, name, typeOnly });
  function reportUnanalyzable(node, source) {
    if (
      !suppressed(node) &&
      targets.some((t) => t.imported && (!t.matchesSource || t.matchesSource(source)))
    ) {
      context.report({ node, messageId: "unanalyzable", data: { name: source } });
    }
  }
  function sourceLoad(node, source) {
    for (const target of targets) {
      if (node.type === "ImportExpression" && target.allowDynamicImports) continue;
      if (target.matchesSource?.(source)) {
        report(
          node,
          target,
          source,
          " Use a static named import so the imported API can be checked.",
        );
      }
    }
  }
  const reexport = reexportVisitor({ targets, report, includeTypeImports });
  function dynamicSource(node, source) {
    const value = specifierValue(source, context, foldConstants);
    if (value !== null) sourceLoad(node, value);
    else reportComputed?.(node, source);
  }
  function member(node) {
    const binding = bindingOf(node.object);
    if (!binding) return;
    const name = memberPropertyName(node);
    if (!name) {
      reportUnanalyzable(node, binding.source);
      return;
    }
    for (const target of targets) if (matches(target, binding, name)) report(node, target, name);
  }
  function destructure(node) {
    const parent = node.parent;
    const value =
      parent.type === "VariableDeclarator"
        ? parent.init
        : parent.type === "AssignmentExpression"
          ? parent.right
          : null;
    const binding = value ? bindingOf(value) : null;
    if (!binding) return;
    for (const property of node.properties) {
      if (property.type === "RestElement") sourceLoad(property, binding.source);
      if (property.type !== "Property") continue;
      const name = patternKey(property);
      const local = patternLocal(property);
      if (!name) {
        reportUnanalyzable(property, binding.source);
        continue;
      }
      if (local) remember(local, binding.source, name);
      for (const target of targets)
        if (matches(target, binding, name)) report(property, target, name);
    }
  }
  function namespaceAlias(node) {
    const value = node.type === "VariableDeclarator" ? node.init : node.right;
    const destination = node.type === "VariableDeclarator" ? node.id : node.left;
    if (!value || destination.type !== "Identifier") return;
    const binding = bindingOf(value);
    if (!binding) return;
    remember(destination, binding.source, null);
  }
  function checkTypeQuery(query, binding) {
    let top = query;
    while (top.parent?.type === "TSParenthesizedType") top = top.parent;
    if (top.parent?.type === "TSIndexedAccessType" && top.parent.objectType === top) {
      const index = top.parent.indexType;
      const lit = index?.type === "TSLiteralType" ? index.literal : null;
      if (lit?.type === "Literal" && typeof lit.value === "string") {
        for (const t of targets)
          if (matches(t, binding, lit.value)) report(top.parent, t, lit.value);
      }
      return;
    }
    sourceLoad(query, binding.source);
  }
  function identifier(node) {
    if (insideImportEquals(node)) return;
    const parent = node.parent;
    if (parent.type === "TSQualifiedName") {
      if (parent.left !== node || !includeTypeImports) return;
      const binding = bindingOf(node, true);
      if (!binding) return;
      for (const t of targets)
        if (matches(t, binding, parent.right.name)) report(parent, t, parent.right.name);
      return;
    }
    if (parent.type === "TSTypeQuery" && parent.exprName === node) {
      if (!includeTypeImports) return;
      const binding = bindingOf(node, true);
      if (binding) checkTypeQuery(parent, binding);
      return;
    }
    if (parent.type === "ExportSpecifier") {
      if (parent.parent?.source || parent.local !== node) return;
      const typeExport = parent.exportKind === "type" || parent.parent?.exportKind === "type";
      if (typeExport && !includeTypeImports) return;
      const binding = bindingOf(node, typeExport);
      if (binding) sourceLoad(typeExport ? parent : node, binding.source);
      return;
    }
    if (!isReference(node) || isWriteTarget(node)) {
      if (includeTypeImports && isTypePosition(node)) {
        const binding = bindingOf(node, true);
        if (binding) sourceLoad(node, binding.source);
      }
      return;
    }
    const binding = bindingOf(node, false);
    if (!binding) return;
    const top = unwrapValueForwarding(node);
    const outer = top.parent;
    if (outer?.type === "MemberExpression" && outer.object === top) return;
    if (
      outer?.type === "VariableDeclarator" &&
      outer.init === top &&
      outer.id.type === "ObjectPattern"
    )
      return;
    if (
      outer?.type === "AssignmentExpression" &&
      outer.operator === "=" &&
      outer.right === top &&
      outer.left.type === "ObjectPattern" &&
      resultDiscarded(outer)
    )
      return;
    sourceLoad(node, binding.source);
  }
  return {
    dynamicSource,
    sourceLoad,
    visitors: {
      MemberExpression: member,
      ObjectPattern: destructure,
      VariableDeclarator: namespaceAlias,
      AssignmentExpression: namespaceAlias,
      ExportNamedDeclaration: reexport,
      ExportAllDeclaration: reexport,
      ...(hasImportTargets ? { Identifier: identifier } : {}),
    },
  };
}

module.exports = { namespaceBinding, matches, namespaceVisitors };
