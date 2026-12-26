"use strict";

const { syntaxParts } = require("./postgres-executor-type-parts");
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
  const parts = syntaxParts(node, context);
  if (parts) return parts.some((part) => typeMatches(part, types, context, options));
  if (node?.type === "TSTypeReference") {
    return node.typeName?.type === "Identifier" && types.has(node.typeName.name);
  }
  if (node?.type === "TSTypeQuery" && node.exprName?.type === "Identifier") {
    return isExecutorTypeQuery(node.exprName, context, options);
  }
  if (node?.type === "TSUnionType") {
    return node.types.some((member) => typeMatches(member, types, context, options));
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
  if (parts) return parts.flatMap((part) => literalMembers(part, context));
  return node?.type === "TSTypeLiteral" ? node.members : [];
}

function inlineTypeMembers(annotation, owner, types, context, options) {
  const members = [];
  for (const member of literalMembers(annotation?.typeAnnotation, context)) {
    if (member.type !== "TSPropertySignature") continue;
    if (member.computed && unwrapExpression(member.key)?.type !== "Literal") continue;
    const key = propertyKeyName(member.key);
    if (key && typeMatches(member.typeAnnotation, types, context, options)) {
      // The type checker has not confirmed this member. The adapter ignores it.
      members.push({ name: owner, property: key, syntactic: true });
    }
  }
  return members;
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
    if (typeMatches(target.typeAnnotation, types, context, options)) names.push(target.name);
    members.push(...inlineTypeMembers(target.typeAnnotation, target.name, types, context, options));
    const declared = declaredProperties(target, context, options);
    for (const property of declared?.names ?? []) {
      if (declared.accepts(property)) members.push({ name: target.name, property });
    }
    return { names, members };
  }
  if (target.type !== "ObjectPattern") return { names, members };
  const fields = literalMembers(target.typeAnnotation?.typeAnnotation, context);
  const declared = declaredProperties(target, context, options);
  for (const property of target.properties) {
    if (property.type !== "Property") continue;
    const value =
      property.value?.type === "AssignmentPattern" ? property.value.left : property.value;
    if (value?.type !== "Identifier") continue;
    const key = propertyKeyName(property.key);
    const inline = fields.some(
      (member) =>
        member.type === "TSPropertySignature" &&
        propertyKeyName(member.key) === key &&
        typeMatches(member.typeAnnotation, types, context, options),
    );
    if (
      inline ||
      (!property.computed && property.value?.type === "Identifier" && declared?.accepts(key))
    ) {
      names.push(value.name);
    }
  }
  return { names, members };
}

module.exports = { parameterExecutors };
