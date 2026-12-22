"use strict";

const { literalString } = require("./logical-call");
const {
  referenceBinding,
  resolveImportTarget,
  typeArgParams,
} = require("./test-no-typed-enqueue-fake-helpers");

const LOCAL_SIGNATURE = Symbol("localSignature");
const CONTRACT_UTILITIES = new Set(["Parameters", "ReturnType"]);

function importTypeSpecifier(node) {
  if (node?.source) return node.source;
  return node?.argument?.type === "TSLiteralType" ? node.argument.literal : node?.argument;
}

function importTypeTarget(node) {
  if (node?.type !== "TSImportType") return null;
  const module = literalString(importTypeSpecifier(node));
  if (!module || node.qualifier?.type !== "Identifier") return null;
  return { name: node.qualifier.name, module };
}

function walkList(nodes, sourceCode, seen, modules, visit = collectSignatureModules) {
  for (const child of nodes ?? []) {
    if (child?.type) visit(child, sourceCode, seen, modules);
  }
}

function collectContractTarget(node, sourceCode, seen, modules) {
  let current = node;
  while (current?.type === "TSParenthesizedType") current = current.typeAnnotation;
  const imported =
    current?.type === "TSTypeReference" && resolveImportTarget(current.typeName, sourceCode);
  if (imported) modules.add(imported.module);
  else collectSignatureModules(current, sourceCode, seen, modules);
}

function followLocalAlias(typeName, sourceCode, seen, modules) {
  const binding = typeName?.type === "Identifier" ? referenceBinding(typeName, sourceCode) : null;
  if (!binding?.defs.length || seen.has(binding)) return;
  const nextSeen = new Set(seen);
  nextSeen.add(binding);
  for (const def of binding.defs) {
    if (def.node?.type === "TSTypeAliasDeclaration") {
      collectSignatureModules(def.node.typeAnnotation, sourceCode, nextSeen, modules);
    }
  }
}

function collectSignatureModules(node, sourceCode, seen, modules) {
  if (!node?.type) return;
  if (node.type === "TSTypeQuery") {
    const target =
      node.exprName?.type === "TSImportType"
        ? importTypeTarget(node.exprName)
        : resolveImportTarget(node.exprName, sourceCode);
    if (target?.module) modules.add(target.module);
    return;
  }
  if (node.type === "TSImportType") {
    walkList(typeArgParams(node), sourceCode, seen, modules);
    return;
  }
  if (node.type === "TSTypeReference") {
    const isContract =
      node.typeName?.type === "Identifier" &&
      CONTRACT_UTILITIES.has(node.typeName.name) &&
      !referenceBinding(node.typeName, sourceCode)?.defs.length;
    if (isContract) {
      walkList(typeArgParams(node), sourceCode, seen, modules, collectContractTarget);
      return;
    }
    followLocalAlias(node.typeName, sourceCode, seen, modules);
    walkList(typeArgParams(node), sourceCode, seen, modules);
    return;
  }
  for (const key of sourceCode.visitorKeys[node.type] ?? []) {
    const value = node[key];
    if (Array.isArray(value)) walkList(value, sourceCode, seen, modules);
    else if (value?.type) collectSignatureModules(value, sourceCode, seen, modules);
  }
}

function signatureModules(node, sourceCode, seen) {
  const modules = new Set();
  for (const param of node.params ?? []) {
    collectSignatureModules(param.typeAnnotation?.typeAnnotation, sourceCode, seen, modules);
  }
  collectSignatureModules(node.returnType?.typeAnnotation, sourceCode, seen, modules);
  return modules.size > 0 ? [...modules] : LOCAL_SIGNATURE;
}

module.exports = { LOCAL_SIGNATURE, importTypeSpecifier, importTypeTarget, signatureModules };
