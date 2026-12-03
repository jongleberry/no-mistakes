"use strict";

const { createImportedSources } = require("./async-source-store");
const { isReassigned } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { patternKey } = require("./playwright-static-call");

function exportKey(node) {
  return node?.name ?? node?.value ?? null;
}

function collectVariableMatches(declaration, exportName, matches) {
  for (const declarator of declaration.declarations) {
    if (declarator.id?.type === "Identifier" && declarator.id.name === exportName) {
      matches.push({ node: declarator.init, id: declarator.id });
    } else if (declarator.id?.type === "ObjectPattern") {
      for (const property of declarator.id.properties) {
        if (property.type !== "Property") continue;
        const target =
          property.value?.type === "AssignmentPattern" ? property.value.left : property.value;
        if (target?.type === "Identifier" && target.name === exportName) {
          matches.push({ node: declarator.init, id: target, memberKey: patternKey(property) });
        }
      }
    }
  }
}

function collectExportMatches(body, exportName) {
  const matches = [];
  const starSources = [];
  for (const statement of body) {
    if (statement.type === "ExportDefaultDeclaration" && exportName === "default") {
      matches.push({ node: statement.declaration });
    } else if (
      statement.type === "ExportAllDeclaration" &&
      statement.exportKind !== "type" &&
      !statement.exported
    ) {
      starSources.push(statement.source.value);
    } else if (statement.type === "ExportNamedDeclaration" && statement.exportKind !== "type") {
      if (statement.declaration?.type === "VariableDeclaration") {
        collectVariableMatches(statement.declaration, exportName, matches);
      } else if (
        statement.declaration?.type === "FunctionDeclaration" &&
        statement.declaration.id?.name === exportName
      ) {
        matches.push({ node: statement.declaration });
      }
      for (const item of statement.specifiers) {
        if (
          item.type !== "ExportNamespaceSpecifier" &&
          item.exportKind !== "type" &&
          exportKey(item.exported) === exportName
        ) {
          matches.push({ local: item.local, source: statement.source });
        }
      }
    }
  }
  return { matches, starSources };
}

function resolveMemberExport(match, filename, imports, moduleSeen, context, checkExpect) {
  const fact = resolveModuleBinding(match.node, context);
  if (fact?.status !== "namespace") return false;
  if (fact.source === "@playwright/test") return match.memberKey === "expect";
  const target = imports.sources.resolve(fact.source, filename);
  return target ? exportedExpect(target, match.memberKey, imports, moduleSeen, checkExpect) : false;
}

function exportedExpect(filename, exportName, imports, moduleSeen, checkExpect) {
  const key = `${filename}\0${exportName}`;
  if (moduleSeen.size >= 32 || moduleSeen.has(key)) return false;
  moduleSeen.add(key);
  const sources = imports.sources;
  const source = sources?.load(filename);
  if (!source) return false;

  const { matches, starSources } = collectExportMatches(source.ast.body, exportName);
  if (matches.length > 1) return false;
  if (matches.length === 1) {
    const match = matches[0];
    if (match.source) {
      const importedName = exportKey(match.local);
      if (!importedName) return false;
      if (match.source.value === "@playwright/test") return importedName === "expect";
      const target = sources.resolve(match.source.value, filename);
      return target
        ? exportedExpect(target, importedName, imports, moduleSeen, checkExpect)
        : false;
    }
    if (match.local)
      return checkExpect(match.local, source.context, new Set(), imports, moduleSeen);
    if (match.id && isReassigned(match.id, source.context)) return false;
    if (match.memberKey) {
      return resolveMemberExport(match, filename, imports, moduleSeen, source.context, checkExpect);
    }
    return match.node
      ? checkExpect(match.node, source.context, new Set(), imports, moduleSeen)
      : false;
  }

  return starSources.some((specifier) => {
    if (specifier === "@playwright/test" && exportName === "expect") return true;
    const target = sources.resolve(specifier, filename);
    return Boolean(target && exportedExpect(target, exportName, imports, moduleSeen, checkExpect));
  });
}

function resolveImportedExpect(fact, context, imports, moduleSeen, checkExpect) {
  if (!imports) return false;
  if (imports.sources === null) imports.sources = createImportedSources(context) || false;
  const target = imports.sources && imports.sources.resolve(fact.source, context.filename);
  return target ? exportedExpect(target, fact.exported, imports, moduleSeen, checkExpect) : false;
}

module.exports = { resolveImportedExpect };
