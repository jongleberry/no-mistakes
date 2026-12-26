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

// An object literal adds fields. Every other intersection constituent must
// independently prove executor identity. In particular, an imported type
// can erase the contract even if a sibling names a configured executor.
function known(node, context, children, literal, matches) {
  const parts = children(node, context);
  return parts
    ? parts.every((part) => known(part, context, children, literal, matches))
    : literal(node) || Boolean(matches?.(node));
}

// Only static data fields are neutral on a named executor. A query
// override, index signature or overload can change the call contract.
function syntaxFields(node) {
  return (
    node?.type === "TSTypeLiteral" &&
    node.members.every(
      (field) =>
        field.type === "TSPropertySignature" &&
        !field.computed &&
        (field.key.name ?? field.key.value) !== "query",
    )
  );
}

function declaredFields(node) {
  const ts = require("typescript");
  return (
    ts.isTypeLiteralNode(node) &&
    node.members.every(
      (field) =>
        ts.isPropertySignature(field) && field.name.text != null && field.name.text !== "query",
    )
  );
}

function knownSyntax(node, context, matches) {
  return known(node, context, syntaxChildren, syntaxFields, matches);
}

// [] distinguishes an opaque intersection from a leaf (null). Wrappers
// around a single reference preserve the existing leaf matching rules.
function syntaxParts(node, context, matches) {
  const parts = syntaxChildren(node, context);
  if (!parts) return null;
  if (node.type === "TSIntersectionType") {
    if (known(node, context, syntaxChildren, (part) => part.type === "TSTypeLiteral")) return parts;
    return knownSyntax(node, context, matches) ? parts : [];
  }
  return syntaxParts(parts[0], context, matches)?.length === 0 ? [] : parts;
}

function declaredParts(node, checker, matches) {
  if (!node) return null;
  const parts = declaredChildren(node, checker);
  if (!parts) return null;
  const ts = require("typescript");
  if (ts.isIntersectionTypeNode(node)) {
    if (known(node, checker, declaredChildren, ts.isTypeLiteralNode)) return parts;
    return known(node, checker, declaredChildren, declaredFields, matches) ? parts : [];
  }
  return declaredParts(parts[0], checker, matches)?.length === 0 ? [] : parts;
}

// The checker can resolve a named options object. Check each constituent
// before normalization erases an unknown sibling or collapses to any.
function opaqueOptions(node, checker) {
  const ts = require("typescript");
  const parts = declaredChildren(node, checker);
  if (!parts) return false;
  if (!ts.isIntersectionTypeNode(node)) return opaqueOptions(parts[0], checker);
  return !known(node, checker, declaredChildren, ts.isTypeLiteralNode, (part) => {
    const type = checker.getTypeFromTypeNode(part);
    return type.isIntersection() || Boolean(type.flags & ts.TypeFlags.Object);
  });
}

function someDeclaredType(node, checker, matches) {
  if (!node) return false;
  let found = false;
  const complete = known(node, checker, declaredChildren, declaredFields, (part) => {
    if (!matches(part)) return false;
    found = true;
    return true;
  });
  return complete && found;
}

module.exports = { opaqueOptions, knownSyntax, syntaxParts, declaredParts, someDeclaredType };
