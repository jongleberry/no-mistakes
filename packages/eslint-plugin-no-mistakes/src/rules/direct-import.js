"use strict";

const { resolveRuntimeVariable } = require("./async-target-bindings");
const { memberPropertyName, propertyName } = require("./ast-property-name");
const { unwrapExpression } = require("./async-ast");

// Only direct ESM imports provide provenance without following local aliases.
function directImport(callee, context, source, allowDefault = false) {
  const target = unwrapExpression(callee);
  const member = target.type === "MemberExpression";
  const root = member ? unwrapExpression(target.object) : target;
  if (root.type !== "Identifier") return null;
  const def = resolveRuntimeVariable(root, context)?.defs[0];
  if (
    def?.type !== "ImportBinding" ||
    def.parent?.type !== "ImportDeclaration" ||
    def.parent.source.value !== source
  )
    return null;
  const spec = def.node;
  if (!member) return spec.type === "ImportSpecifier" ? propertyName(spec.imported) : null;
  if (
    spec.type === "ImportNamespaceSpecifier" ||
    (allowDefault && spec.type === "ImportDefaultSpecifier")
  )
    return memberPropertyName(target);
  return null;
}
module.exports = { directImport };
