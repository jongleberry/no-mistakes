"use strict";

const { syntaxParts, knownSyntax } = require("./postgres-executor-type-parts");
const { unwrapExpression } = require("./async-ast");
const { resolveModuleBinding } = require("./postgres-module-binding");
const { resolveVariable } = require("./postgres-query-text");
const { variableIsImportedExecutor } = require("./postgres-no-executor-adapter-binding");

function isExecutorTypeQuery(identifier, context, options) {
  if (options.legacyAdapterScope) return false;
  if (variableIsImportedExecutor(resolveVariable(identifier, context), options)) return true;
  const binding = resolveModuleBinding(identifier, context);
  return (
    binding?.status === "resolved" &&
    binding.via === "destructure" &&
    options.executorNames.includes(binding.name) &&
    (!options.importSpecifier || binding.source === options.importSpecifier)
  );
}

function typeMatches(annotation, types, context, options) {
  const node = annotation?.type === "TSTypeAnnotation" ? annotation.typeAnnotation : annotation;
  const parts = syntaxParts(node, context, (part) => typeMatches(part, types, context, options));
  if (parts) return parts.some((part) => typeMatches(part, types, context, options));
  if (node?.type === "TSTypeReference") {
    return node.typeName?.type === "Identifier" && types.has(node.typeName.name);
  }
  if (node?.type === "TSTypeQuery" && node.exprName?.type === "Identifier") {
    return isExecutorTypeQuery(node.exprName, context, options);
  }
  if (node?.type === "TSUnionType") {
    const callable = node.types.filter(
      (member) => !["TSNullKeyword", "TSUndefinedKeyword"].includes(member.type),
    );
    return (
      callable.length > 0 &&
      callable.every((member) => typeMatches(member, types, context, options))
    );
  }
  return false;
}

function propertyKeyName(key) {
  const value = unwrapExpression(key);
  if (value?.type === "Identifier") return value.name;
  return value?.type === "Literal" ? String(value.value) : null;
}

function literalMembers(node, context) {
  const parts = syntaxParts(node, context);
  if (!parts) return node?.type === "TSTypeLiteral" ? node.members : null;
  // A named or unresolved constituent can redeclare any inline property.
  // Leave the whole contract to declaredProperties when type services exist.
  const groups = parts.map((part) => literalMembers(part, context));
  return groups.includes(null) ? null : groups.flat();
}

function inlineExecutorKeys(annotation, types, context, options) {
  const keys = new Set();
  const opaque = new Set();
  for (const member of literalMembers(annotation?.typeAnnotation, context) ?? []) {
    if (member.type !== "TSPropertySignature") continue;
    if (member.computed && unwrapExpression(member.key)?.type !== "Literal") continue;
    const key = propertyKeyName(member.key);
    if (!key) continue;
    if (
      !knownSyntax(member.typeAnnotation?.typeAnnotation, context, (part) =>
        typeMatches(part, types, context, options),
      )
    )
      opaque.add(key);
    else if (typeMatches(member.typeAnnotation, types, context, options)) keys.add(key);
  }
  for (const key of opaque) keys.delete(key);
  return keys;
}

function declaredProperties(target, context, options) {
  if (options.executorTypeNames.length === 0) return null;
  const services = context?.sourceCode?.parserServices;
  const annotation = target.typeAnnotation?.typeAnnotation;
  if (syntaxParts(annotation, context)?.length === 0) return null;
  // Parser autofix fallback programs cannot resolve imported option contracts.
  if (
    !services?.program ||
    services.program.getCompilerOptions().noResolve ||
    !services.esTreeNodeToTSNodeMap ||
    !annotation
  )
    return null;
  const node = services.esTreeNodeToTSNodeMap.get(annotation);
  if (!node) return null;
  const checker = services.program.getTypeChecker();
  const {
    declaredOptionType,
    optionObjectType,
  } = require("./postgres-no-executor-adapter-options");
  return {
    names: optionObjectType(node, checker)
      .getProperties()
      .map((symbol) => symbol.name),
    accepts: (property) => declaredOptionType(node, property, checker, options),
  };
}

// Syntax-only inline contracts retain legacy behavior. Named/interface/alias
// contracts require the same explicit imported type identity as the adapter.
function parameterExecutors(param, types, context, options) {
  const target = param.type === "AssignmentPattern" ? param.left : param;
  const names = [];
  const members = [];
  if (target.type === "Identifier") {
    // Direct callable parameters historically also select a union with an
    // explicit callback signature. Keep that rule out of property proof.
    const type = target.typeAnnotation?.typeAnnotation;
    const branches =
      type?.type === "TSUnionType"
        ? type.types.filter(
            (part) =>
              !["TSFunctionType", "TSNullKeyword", "TSUndefinedKeyword"].includes(part.type),
          )
        : [type];
    if (branches.length && branches.every((part) => typeMatches(part, types, context, options)))
      names.push(target.name);
    for (const property of inlineExecutorKeys(target.typeAnnotation, types, context, options)) {
      members.push({ name: target.name, property, syntactic: true });
    }
    const declared = declaredProperties(target, context, options);
    for (const property of declared?.names ?? []) {
      if (declared.accepts(property)) members.push({ name: target.name, property });
    }
    return { names, members };
  }
  if (target.type !== "ObjectPattern") return { names, members };
  const fields = inlineExecutorKeys(target.typeAnnotation, types, context, options);
  const declared = declaredProperties(target, context, options);
  for (const property of target.properties) {
    if (property.type !== "Property") continue;
    const value =
      property.value?.type === "AssignmentPattern" ? property.value.left : property.value;
    if (value?.type !== "Identifier") continue;
    const key = propertyKeyName(property.key);
    if (
      fields.has(key) ||
      (!property.computed && property.value?.type === "Identifier" && declared?.accepts(key))
    ) {
      names.push(value.name);
    }
  }
  return { names, members };
}

module.exports = { parameterExecutors };
