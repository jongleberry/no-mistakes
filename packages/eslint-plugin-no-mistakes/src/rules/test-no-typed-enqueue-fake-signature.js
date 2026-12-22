"use strict";

const { literalString } = require("./logical-call");
const {
  namespaceModule,
  referenceBinding,
  resolveImportTarget,
  typeArgParams,
} = require("./test-no-typed-enqueue-fake-helpers");

const LOCAL_SIGNATURE = Symbol("localSignature");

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

function collectQueryModule(exprName, sourceCode, modules) {
  const target =
    exprName?.type === "TSImportType"
      ? importTypeTarget(exprName)
      : resolveImportTarget(exprName, sourceCode);
  if (target?.module) {
    modules.add(target.module);
    return;
  }
  if (exprName?.type === "TSImportType" && !exprName.qualifier) {
    const mod = literalString(importTypeSpecifier(exprName));
    if (mod) modules.add(mod);
  } else if (exprName?.type === "Identifier") {
    const mod = namespaceModule(exprName, sourceCode, true);
    if (mod) modules.add(mod);
  }
}

function collectSignatureModules(node, sourceCode, seen, modules) {
  if (!node?.type) return;
  if (node.type === "TSTypeQuery") {
    collectQueryModule(node.exprName, sourceCode, modules);
    return;
  }
  if (node.type === "TSImportType") {
    const mod = literalString(importTypeSpecifier(node));
    if (mod) modules.add(mod);
    for (const arg of typeArgParams(node) ?? []) {
      collectSignatureModules(arg, sourceCode, seen, modules);
    }
    return;
  }
  if (node.type === "TSTypeReference") {
    const imported = resolveImportTarget(node.typeName, sourceCode);
    if (imported) modules.add(imported.module);
    else if (node.typeName?.type === "Identifier") {
      const binding = referenceBinding(node.typeName, sourceCode);
      if (binding?.defs.length && !seen.has(binding)) {
        const nextSeen = new Set(seen);
        nextSeen.add(binding);
        for (const def of binding.defs) {
          if (def.node?.type === "TSTypeAliasDeclaration") {
            collectSignatureModules(def.node.typeAnnotation, sourceCode, nextSeen, modules);
          }
        }
      }
    }
    for (const arg of typeArgParams(node) ?? []) {
      collectSignatureModules(arg, sourceCode, seen, modules);
    }
    return;
  }
  for (const key of sourceCode.visitorKeys[node.type] ?? []) {
    const value = node[key];
    if (Array.isArray(value)) {
      for (const child of value) {
        if (child?.type) collectSignatureModules(child, sourceCode, seen, modules);
      }
    } else if (value?.type) {
      collectSignatureModules(value, sourceCode, seen, modules);
    }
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
