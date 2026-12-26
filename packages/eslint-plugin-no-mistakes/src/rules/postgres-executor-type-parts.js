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

// A matching sibling cannot establish the contract of an opaque intersection.
// Stop at ordinary references and object fields, which describe other values.
function opaque(node, context, children, keyword) {
  if (keyword(node)) return true;
  return children(node, context)?.some((part) => opaque(part, context, children, keyword)) ?? false;
}

function opaqueSyntax(node, context) {
  return Boolean(
    node &&
    opaque(node, context, syntaxChildren, (part) =>
      ["TSAnyKeyword", "TSUnknownKeyword", "TSNeverKeyword"].includes(part.type),
    ),
  );
}

function syntaxParts(node, context) {
  const parts = syntaxChildren(node, context);
  return parts && opaqueSyntax(node, context) ? [] : parts;
}

function opaqueDeclared(node, checker) {
  const { AnyKeyword, UnknownKeyword, NeverKeyword } = require("typescript").SyntaxKind;
  return Boolean(
    node &&
    opaque(node, checker, declaredChildren, (part) =>
      [AnyKeyword, UnknownKeyword, NeverKeyword].includes(part.kind),
    ),
  );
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
