"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName, resolveRuntimeVariable } = require("./async-target-bindings");
const { requireSource } = require("./async-target-sources");
const { imported } = require("./local-policy");

const INTRINSIC_RE = /^[a-z]|-/;

function isRuntimeDef(def) {
  return (
    !["Type", "TypeParameter"].includes(def.type) &&
    !(
      def.type === "ImportBinding" &&
      (def.node?.importKind === "type" || def.parent?.importKind === "type")
    )
  );
}

function intrinsicName(nameNode) {
  if (nameNode.type === "JSXIdentifier" && INTRINSIC_RE.test(nameNode.name)) {
    return nameNode.name;
  }
  if (nameNode.type === "JSXNamespacedName") {
    return `${nameNode.namespace.name}:${nameNode.name.name}`;
  }
  return null;
}

function jsxNameParts(nameNode) {
  if (nameNode.type === "JSXIdentifier") return { root: nameNode, members: [] };
  if (nameNode.type !== "JSXMemberExpression") return null;
  const members = [];
  let current = nameNode;
  while (current.type === "JSXMemberExpression") {
    if (current.property?.type !== "JSXIdentifier") return null;
    members.unshift(current.property.name);
    current = current.object;
  }
  return current.type === "JSXIdentifier" ? { root: current, members } : null;
}

function destructuredKey(pattern, localName) {
  for (const property of pattern.properties) {
    if (property.type !== "Property") continue;
    if (property.value?.type !== "Identifier" || property.value.name !== localName) continue;
    return memberPropertyName({ property: property.key, computed: property.computed });
  }
  return null;
}

function resolveImportBinding(def, members) {
  const origin = imported(def);
  if (!origin) return null;
  const isImportEquals =
    def.parent?.type === "TSImportEqualsDeclaration" ||
    def.node?.type === "TSImportEqualsDeclaration";
  if (origin.name === "*") {
    if (members.length === 1) return { source: origin.source, imported: members[0] };
    if (members.length === 0 && isImportEquals) {
      return { source: origin.source, imported: "default" };
    }
    return null;
  }
  return members.length === 0 ? { source: origin.source, imported: origin.name } : null;
}

function resolveImportFromExpression(expr, members, context, seen) {
  const value = unwrapExpression(expr);
  if (!value) return null;
  const required = requireSource(value, context);
  if (required) {
    if (members.length === 0) return { source: required, imported: "default" };
    if (members.length === 1) return { source: required, imported: members[0] };
    return null;
  }
  if (value.type === "Identifier") {
    return resolveImportFromVariable(
      resolveRuntimeVariable(value, context),
      members,
      context,
      seen,
    );
  }
  if (value.type === "MemberExpression") {
    const property = memberPropertyName(value);
    if (property === null) return null;
    return resolveImportFromExpression(value.object, [property, ...members], context, seen);
  }
  return null;
}

function resolveImportFromVariable(variable, members, context, seen) {
  if (!variable || seen.has(variable)) return null;
  const defs = variable.defs.filter(isRuntimeDef);
  if (defs.length !== 1) return null;
  if (variable.references?.some((ref) => ref.isWrite() && !ref.init)) return null;
  seen.add(variable);
  const def = defs[0];
  if (def.type === "ImportBinding") return resolveImportBinding(def, members);
  if (def.type !== "Variable" || def.parent?.kind !== "const" || !def.node?.init) return null;
  if (def.node.id.type === "Identifier") {
    return resolveImportFromExpression(def.node.init, members, context, seen);
  }
  if (def.node.id.type === "ObjectPattern") {
    const prop = destructuredKey(def.node.id, def.name.name);
    if (prop === null) return null;
    return resolveImportFromExpression(def.node.init, [prop, ...members], context, seen);
  }
  return null;
}

function resolveJsxImport(nameNode, context) {
  const parts = jsxNameParts(nameNode);
  if (!parts || parts.root.name === "this") return null;
  if (parts.members.length === 0 && INTRINSIC_RE.test(parts.root.name)) return null;
  return resolveImportFromVariable(
    resolveRuntimeVariable(parts.root, context),
    parts.members,
    context,
    new Set(),
  );
}

module.exports = { intrinsicName, resolveJsxImport };
