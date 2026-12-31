"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  literalString,
  propertyName,
  staticComputedPropertyName,
  stringMemberPropertyName,
} = require("./ast-property-name");

const UNSTABLE_BINDING_DEF_TYPES = new Set(["Parameter", "CatchClause", "FunctionName"]);
const reassignmentByContext = new WeakMap();

function variableInScope(scope, name) {
  // Parser-provided scopes have a name index. The source proof adapter
  // supplies array-only scopes. A miss in either still checks the parent.
  return typeof scope.set?.get === "function"
    ? scope.set.get(name)
    : scope.variables.find((candidate) => candidate.name === name);
}

function findVariable(scope, name) {
  while (scope) {
    const variable = variableInScope(scope, name);
    if (variable) return variable;
    scope = scope.upper;
  }
  return null;
}

function stableVariable(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return null;
  const def = variable.defs[0];
  return def.type === "Variable" && def.node?.id?.type === "Identifier" ? variable : null;
}

function resolveVariable(node, context) {
  return findVariable(context.sourceCode.getScope(node), node.name);
}

// Erased declarations cannot shadow runtime globals such as Function or Map.
function resolveRuntimeVariable(node, context) {
  let scope = context.sourceCode.getScope(node);
  while (scope) {
    const variable = variableInScope(scope, node.name);
    if (
      variable?.defs.some(
        (definition) =>
          !["Type", "TypeParameter"].includes(definition.type) &&
          !(
            definition.type === "ImportBinding" &&
            (definition.node.importKind === "type" || definition.parent.importKind === "type")
          ),
      )
    )
      return variable;
    scope = scope.upper;
  }
  return null;
}

function staticImportSource(definition) {
  if (definition?.type !== "ImportBinding") return null;
  const { node, parent } = definition;
  if (node.importKind === "type" || parent?.importKind === "type") return null;
  if (node.type === "TSImportEqualsDeclaration") {
    const reference = node.moduleReference;
    return reference.type === "TSExternalModuleReference"
      ? literalString(unwrapExpression(reference.expression))
      : null;
  }
  const source = (parent ?? node.parent)?.source?.value;
  return typeof source === "string" ? source : null;
}

function isLocalRequire(id, context) {
  const variable = resolveRuntimeVariable(id, context);
  return Boolean(variable?.defs.some((def) => def.type !== "ImplicitGlobalVariable"));
}

function isReassigned(id, context) {
  const variable = resolveVariable(id, context);
  if (!variable) return false;
  let reassignments = reassignmentByContext.get(context);
  if (!reassignments) {
    reassignments = new WeakMap();
    reassignmentByContext.set(context, reassignments);
  }
  if (reassignments.has(variable)) return reassignments.get(variable);

  const writes = variable.references.filter((reference) => reference.isWrite());
  const initializationSites = new Set(
    writes.filter((reference) => reference.init).map((reference) => reference.identifier),
  );
  const isVar = variable.defs.some(
    (definition) => definition.type === "Variable" && definition.parent?.kind === "var",
  );
  const reassigned =
    writes.some((reference) => !reference.init) ||
    (isVar && initializationSites.size > 1) ||
    variable.defs.some((definition) => UNSTABLE_BINDING_DEF_TYPES.has(definition.type));
  reassignments.set(variable, reassigned);
  return reassigned;
}

function bindingIdentifier(node) {
  if (node?.type === "Identifier") return node;
  return node?.type === "AssignmentPattern" && node.left.type === "Identifier" ? node.left : null;
}

function recordObjectPatternBindings(pattern, source, recordDirect) {
  for (const property of pattern.properties) {
    if (property.type !== "Property") continue;
    const name = property.computed
      ? staticComputedPropertyName(property.key)
      : propertyName(property.key);
    if (name) recordDirect(bindingIdentifier(property.value), source, name);
  }
}

function stableConstInitializer(node, context, seen) {
  if (node?.type !== "Identifier") return null;
  const variable = resolveVariable(node, context);
  if (
    !variable ||
    seen.has(variable) ||
    variable.defs.length !== 1 ||
    isReassigned(node, context)
  ) {
    return null;
  }
  const def = variable.defs[0];
  if (
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    def.node?.id?.type !== "Identifier"
  ) {
    return null;
  }
  seen.add(variable);
  return def.node.init;
}

function namespaceSourceFromInit(init, context, namespaceBindings) {
  const expression = unwrapExpression(init);
  if (expression?.type !== "Identifier") return null;
  return namespaceBindings.get(resolveVariable(expression, context)) || null;
}

module.exports = {
  findVariable,
  isLocalRequire,
  isReassigned,
  memberPropertyName: stringMemberPropertyName,
  namespaceSourceFromInit,
  recordObjectPatternBindings,
  resolveVariable,
  resolveRuntimeVariable,
  stableConstInitializer,
  stableVariable,
  staticImportSource,
};
