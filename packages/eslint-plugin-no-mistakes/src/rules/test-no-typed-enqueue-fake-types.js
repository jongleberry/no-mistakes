"use strict";

const { literalString } = require("./logical-call");
const {
  namespaceModule,
  referenceBinding,
  resolveImportTarget,
  typeArgParams,
} = require("./test-no-typed-enqueue-fake-helpers");
const {
  LOCAL_SIGNATURE,
  importTypeSpecifier,
  importTypeTarget,
  signatureModules,
} = require("./test-no-typed-enqueue-fake-signature");

const toModules = (mod) => (mod ? [mod] : null);

function unwrapParenthesizedType(node) {
  let current = node;
  while (current?.type === "TSParenthesizedType") current = current.typeAnnotation;
  return current;
}

function unwrapNonNullable(node, sourceCode) {
  let current = unwrapParenthesizedType(node);
  while (current?.type === "TSTypeReference") {
    const { typeName } = current;
    if (
      typeName?.type !== "Identifier" ||
      typeName.name !== "NonNullable" ||
      referenceBinding(typeName, sourceCode)?.defs.length
    ) {
      break;
    }
    const args = typeArgParams(current);
    if (args?.length !== 1) break;
    current = unwrapParenthesizedType(args[0]);
  }
  return current;
}

function indexedAccessKey(node) {
  const indexType = unwrapParenthesizedType(node?.indexType);
  return indexType?.type === "TSLiteralType" ? literalString(indexType.literal) : null;
}

function propertyKey(member) {
  if (
    member?.type !== "TSPropertySignature" &&
    !(member?.type === "TSMethodSignature" && (!member.kind || member.kind === "method"))
  ) {
    return null;
  }
  if (!member.computed && member.key?.type === "Identifier") return member.key.name;
  return literalString(member.key);
}

function findMemberType(members, key) {
  for (const member of members ?? []) {
    if (propertyKey(member) !== key) continue;
    return member.type === "TSMethodSignature"
      ? member
      : (member.typeAnnotation?.typeAnnotation ?? null);
  }
  return null;
}

function stripNullishUnion(node, sourceCode) {
  if (node?.type !== "TSUnionType") return node;
  const nonNullish = node.types.filter(
    (part) => part.type !== "TSUndefinedKeyword" && part.type !== "TSNullKeyword",
  );
  return nonNullish.length === 1 ? unwrapNonNullable(nonNullish[0], sourceCode) : null;
}

function resolvePropertyModule(propType, sourceCode, seen) {
  const unwrapped = stripNullishUnion(unwrapNonNullable(propType, sourceCode), sourceCode);
  if (!unwrapped) return null;
  if (unwrapped.type === "TSFunctionType" || unwrapped.type === "TSMethodSignature") {
    return signatureModules(unwrapped, sourceCode, seen);
  }
  if (unwrapped.type === "TSTypeQuery") {
    const target =
      unwrapped.exprName?.type === "TSImportType"
        ? importTypeTarget(unwrapped.exprName)
        : resolveImportTarget(unwrapped.exprName, sourceCode);
    return toModules(target?.module);
  }
  if (unwrapped.type === "TSImportType") return toModules(importTypeTarget(unwrapped)?.module);
  if (unwrapped.type === "TSIndexedAccessType") {
    const innerKey = indexedAccessKey(unwrapped);
    return innerKey === null
      ? null
      : resolveIndexedAccessModule(unwrapped.objectType, innerKey, sourceCode, seen);
  }
  if (unwrapped.type !== "TSTypeReference" || unwrapped.typeName?.type !== "Identifier") {
    return null;
  }
  const imported = resolveImportTarget(unwrapped.typeName, sourceCode);
  if (imported) return [imported.module];
  const binding = referenceBinding(unwrapped.typeName, sourceCode);
  if (!binding?.defs.length || seen.has(binding)) return null;
  const nextSeen = new Set(seen);
  nextSeen.add(binding);
  for (const def of binding.defs) {
    if (def.node?.type === "TSTypeAliasDeclaration") {
      const found = resolvePropertyModule(def.node.typeAnnotation, sourceCode, nextSeen);
      if (found) return found;
    }
  }
  return null;
}

function resolveFromBinding(identifier, key, sourceCode, seen) {
  const binding = referenceBinding(identifier, sourceCode);
  if (!binding?.defs.length || seen.has(binding)) return null;
  const nextSeen = new Set(seen);
  nextSeen.add(binding);
  for (const def of binding.defs) {
    if (def.node?.type === "TSTypeAliasDeclaration") {
      const found = resolveIndexedAccessModule(def.node.typeAnnotation, key, sourceCode, nextSeen);
      if (found) return found;
    } else if (def.node?.type === "TSInterfaceDeclaration") {
      const direct = findMemberType(def.node.body?.body, key);
      if (direct) return resolvePropertyModule(direct, sourceCode, nextSeen);
      for (const clause of def.node.extends ?? []) {
        if (clause.expression?.type !== "Identifier") continue;
        const parent = resolveFromBinding(clause.expression, key, sourceCode, nextSeen);
        if (parent) return parent;
      }
    }
  }
  return null;
}

function resolveIndexedAccessModule(objectType, key, sourceCode, seen = new Set()) {
  const unwrapped = unwrapNonNullable(objectType, sourceCode);
  if (!unwrapped) return null;
  if (unwrapped.type === "TSTypeQuery") {
    if (unwrapped.exprName?.type === "TSImportType" && !unwrapped.exprName.qualifier) {
      return toModules(literalString(importTypeSpecifier(unwrapped.exprName)));
    }
    return unwrapped.exprName?.type === "Identifier"
      ? toModules(namespaceModule(unwrapped.exprName, sourceCode, true))
      : null;
  }
  if (unwrapped.type === "TSImportType" && !unwrapped.qualifier) {
    return toModules(literalString(importTypeSpecifier(unwrapped)));
  }
  if (unwrapped.type === "TSTypeLiteral") {
    const direct = findMemberType(unwrapped.members, key);
    return direct ? resolvePropertyModule(direct, sourceCode, seen) : null;
  }
  if (unwrapped.type === "TSIntersectionType") {
    for (const part of unwrapped.types) {
      const found = resolveIndexedAccessModule(part, key, sourceCode, seen);
      if (found) return found;
    }
    return null;
  }
  if (unwrapped.type === "TSTypeReference" && unwrapped.typeName?.type === "Identifier") {
    return resolveFromBinding(unwrapped.typeName, key, sourceCode, seen);
  }
  return null;
}

module.exports = {
  LOCAL_SIGNATURE,
  importTypeTarget,
  indexedAccessKey,
  resolveIndexedAccessModule,
  unwrapNonNullable,
  unwrapParenthesizedType,
};
