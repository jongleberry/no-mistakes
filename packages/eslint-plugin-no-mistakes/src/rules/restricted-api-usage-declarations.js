"use strict";

const { matches } = require("./restricted-api-usage-namespace-helpers");
const { targetMatchesSource } = require("./restricted-api-usage-sources");

// The module a static import or `export ... from` declaration names.
function declarationSource(node) {
  if (node.type !== "TSImportEqualsDeclaration") return node.source?.value;
  return node.moduleReference?.expression?.value;
}

function typeOnlyDeclaration(node) {
  if (node.importKind === "type" || node.exportKind === "type") return true;
  const specifiers = node.specifiers ?? [];
  return (
    specifiers.length > 0 &&
    specifiers.every((item) => item.importKind === "type" || item.exportKind === "type")
  );
}

// The first target that bans this whole declaration.
function declarationBan(targets, node, includeTypeImports) {
  const source = declarationSource(node);
  if (typeof source !== "string") return null;
  if (!includeTypeImports && typeOnlyDeclaration(node)) return null;
  const target = targets.find(
    (item) => item.allImportDeclarations && targetMatchesSource(item, source),
  );
  return target ? { target, source } : null;
}

function reexportVisitor({ targets, report, includeTypeImports }) {
  return (node) => {
    if (!node.source || (!includeTypeImports && node.exportKind === "type")) return;
    const banned = declarationBan(targets, node, includeTypeImports);
    if (banned) {
      report(node, banned.target, banned.source);
      return;
    }
    const binding = { source: node.source.value };
    for (const target of targets) {
      if (node.type === "ExportAllDeclaration") {
        if (target.source !== undefined && targetMatchesSource(target, binding.source)) {
          report(node, target, binding.source);
        }
        continue;
      }
      for (const specifier of node.specifiers) {
        if (!includeTypeImports && specifier.exportKind === "type") continue;
        const name = specifier.local.name ?? specifier.local.value;
        if (matches(target, binding, name)) report(specifier, target, name);
      }
    }
  };
}

module.exports = { declarationBan, reexportVisitor };
