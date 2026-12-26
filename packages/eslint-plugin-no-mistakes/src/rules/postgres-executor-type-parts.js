"use strict";

const { resolveVariable } = require("./postgres-query-text");

// Only transparent wrappers expose the inner receiver. A generic argument
// alone says nothing about whether its container executes SQL.
function syntaxChildren(node, context) {
  if (node?.type === "TSIntersectionType") return node.types;
  if (
    node?.type === "TSParenthesizedType" ||
    (node?.type === "TSTypeOperator" && node.operator === "readonly")
  ) {
    return [node.typeAnnotation];
  }
  if (
    node?.type === "TSTypeReference" &&
    node.typeName?.name === "Readonly" &&
    node.typeArguments?.params.length === 1 &&
    !resolveVariable(node.typeName, context)?.defs.length
  ) {
    return node.typeArguments.params;
  }
  return null;
}

function declaredChildren(node, checker) {
  const ts = require("typescript");
  if (ts.isIntersectionTypeNode(node)) {
    return node.types;
  }
  if (
    ts.isParenthesizedTypeNode(node) ||
    (ts.isTypeOperatorNode(node) && node.operator === ts.SyntaxKind.ReadonlyKeyword)
  ) {
    return [node.type];
  }
  if (node.typeName?.text === "Readonly" && node.typeArguments?.length === 1) {
    const symbol = checker.getSymbolAtLocation(node.typeName);
    if (
      symbol &&
      symbol === checker.resolveName("Readonly", undefined, ts.SymbolFlags.Type, false)
    ) {
      return node.typeArguments;
    }
  }
  return null;
}

// Follow aliases only to disprove a contract. Their names cannot introduce
// executor identity. Stop at fields and unrelated generic arguments.
function opaque(node, context, children, inspect, seen = new Map(), depth = 0) {
  if (!node) return false;
  if (seen.has(node)) return seen.get(node);
  if (depth >= 64) return true;
  const parts = children(node, context) ?? inspect(node, context);
  if (parts === true) return true;
  if (!parts) return false;
  seen.set(node, true);
  const result = parts.some((part) => opaque(part, context, children, inspect, seen, depth + 1));
  seen.set(node, result);
  return result;
}

function opaqueSyntax(node, context) {
  return opaque(node, context, syntaxChildren, (part) => {
    if (["TSAnyKeyword", "TSUnknownKeyword", "TSNeverKeyword"].includes(part.type)) return true;
    if (["TSIndexedAccessType", "TSConditionalType", "TSImportType"].includes(part.type))
      return true;
    if (part.type === "TSUnionType") return part.types;
    if (part.type !== "TSTypeReference") return null;
    const defs = resolveVariable(part.typeName, context)?.defs;
    if (defs?.some((def) => def.node.type === "TSTypeParameter")) return true;
    const alias = defs?.find((def) => def.node.type === "TSTypeAliasDeclaration");
    if (alias?.node.typeParameters) return true;
    return alias ? [alias.node.typeAnnotation] : null;
  });
}

function syntaxParts(node, context) {
  const parts = syntaxChildren(node, context);
  return parts && opaqueSyntax(node, context) ? [] : parts;
}

function opaqueDeclared(node, checker) {
  const ts = require("typescript");
  const { AnyKeyword, UnknownKeyword, NeverKeyword } = ts.SyntaxKind;
  return opaque(node, checker, declaredChildren, (part) => {
    if ([AnyKeyword, UnknownKeyword, NeverKeyword].includes(part.kind)) return true;
    if (
      ts.isIndexedAccessTypeNode(part) ||
      ts.isConditionalTypeNode(part) ||
      ts.isImportTypeNode(part)
    )
      return true;
    if (ts.isUnionTypeNode(part)) return part.types;
    if (!ts.isTypeReferenceNode(part)) return null;
    const symbol = checker.getSymbolAtLocation(part.typeName);
    if (symbol?.declarations?.some(ts.isTypeParameterDeclaration)) return true;
    const alias = symbol?.declarations?.find(ts.isTypeAliasDeclaration);
    if (alias?.typeParameters) return true;
    return alias ? [alias.type] : null;
  });
}

function declaredParts(node, checker) {
  if (!node) return null;
  const parts = declaredChildren(node, checker);
  return parts && opaqueDeclared(node, checker) ? [] : parts;
}

function someDeclaredType(node, checker, matches) {
  if (!node) return false;
  const parts = declaredParts(node, checker);
  return parts ? parts.some((part) => someDeclaredType(part, checker, matches)) : matches(node);
}

module.exports = { opaqueSyntax, opaqueDeclared, syntaxParts, declaredParts, someDeclaredType };
