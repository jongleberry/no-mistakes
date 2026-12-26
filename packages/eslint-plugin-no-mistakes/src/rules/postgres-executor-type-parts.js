"use strict";

const { resolveVariable } = require("./postgres-query-text");

// Only transparent wrappers expose the inner receiver. A generic argument
// alone says nothing about whether its container executes SQL.
function syntaxParts(node, context) {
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

function someDeclaredType(node, checker, matches) {
  if (!node) return false;
  const ts = require("typescript");
  if (ts.isIntersectionTypeNode(node)) {
    return node.types.some((part) => someDeclaredType(part, checker, matches));
  }
  if (
    ts.isParenthesizedTypeNode(node) ||
    (ts.isTypeOperatorNode(node) && node.operator === ts.SyntaxKind.ReadonlyKeyword)
  ) {
    return someDeclaredType(node.type, checker, matches);
  }
  if (node.typeName?.text === "Readonly" && node.typeArguments?.length === 1) {
    const symbol = checker.getSymbolAtLocation(node.typeName);
    if (
      symbol &&
      symbol === checker.resolveName("Readonly", undefined, ts.SymbolFlags.Type, false)
    ) {
      return someDeclaredType(node.typeArguments[0], checker, matches);
    }
  }
  return matches(node);
}

module.exports = { syntaxParts, someDeclaredType };
