"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { createImportedSources } = require("./async-source-store");
const { resolveVariable, staticImportSource } = require("./async-target-bindings");
const { literalString } = require("./module-mock-helpers");

const MAX_EXPORT_DEPTH = 32;
const DECLARATION_FILE = /\.d\.[cm]?ts$/;

function valueDefs(variable) {
  return variable.defs.filter((def) => def.node?.type !== "TSDeclareFunction");
}

function isUnmodifiedVariable(variable) {
  return (
    valueDefs(variable).length === 1 &&
    !variable.references.some((ref) => ref.isWrite() && !ref.init)
  );
}

function collectExportMatches(body, exportName, context) {
  const matches = [];
  for (const stmt of body) {
    if (exportName === "default" && stmt.type === "ExportDefaultDeclaration") {
      const decl = unwrapExpression(stmt.declaration);
      if (isFunction(decl)) matches.push({ fn: decl, context });
      else if (decl?.type === "Identifier") matches.push({ local: decl });
    }
    if (stmt.type !== "ExportNamedDeclaration" || stmt.exportKind === "type") continue;
    const decl = stmt.declaration;
    if (exportName !== "default" && decl) {
      if (decl.type === "FunctionDeclaration" && decl.id?.name === exportName) {
        matches.push({ local: decl.id });
      } else if (decl.type === "VariableDeclaration" && decl.kind === "const") {
        for (const item of decl.declarations) {
          if (item.id.type === "Identifier" && item.id.name === exportName) {
            matches.push({ local: item.id });
          }
        }
      }
    }
    for (const spec of stmt.specifiers) {
      if (spec.exportKind === "type") continue;
      if ((spec.exported.name ?? spec.exported.value) !== exportName) continue;
      matches.push(
        stmt.source
          ? { reexportSource: stmt.source.value, reexportName: spec.local.name ?? spec.local.value }
          : { local: spec.local },
      );
    }
  }
  return matches;
}

function createHelperCalleeResolver(rootContext, sourceFacts) {
  function getSources(ownerContext) {
    if (ownerContext.sourceCode.parserServices?.program?.getCompilerOptions().noResolve) {
      return null;
    }
    if (sourceFacts.sources === null) {
      sourceFacts.sources = createImportedSources(rootContext) || false;
    }
    return sourceFacts.sources || null;
  }

  function resolveExported(filename, exportName, sources, seen) {
    if (!filename || DECLARATION_FILE.test(filename)) return null;
    const visitKey = `${filename}\0${exportName}`;
    if (seen.size >= MAX_EXPORT_DEPTH || seen.has(visitKey)) return null;
    seen.add(visitKey);
    const source = sources.load(filename);
    if (!source) return null;
    const matches = collectExportMatches(source.ast.body, exportName, source.context);
    if (matches.length === 1) {
      const match = matches[0];
      if (match.fn) return { fn: match.fn, context: match.context };
      if (match.reexportSource) {
        return resolveExported(
          sources.resolve(match.reexportSource, filename),
          match.reexportName,
          sources,
          seen,
        );
      }
      return resolveIdentifier(match.local, source.context, seen);
    }
    if (matches.length > 1 || exportName === "default") return null;
    const starMatches = [];
    for (const stmt of source.ast.body) {
      if (stmt.type !== "ExportAllDeclaration" || stmt.exportKind === "type" || stmt.exported) {
        continue;
      }
      const found = resolveExported(
        sources.resolve(stmt.source.value, filename),
        exportName,
        sources,
        new Set(seen),
      );
      if (found) starMatches.push(found);
    }
    return starMatches.length === 1 ? starMatches[0] : null;
  }

  function resolveIdentifier(id, ownerContext, seen) {
    const variable = resolveVariable(id, ownerContext);
    if (!variable || seen.has(variable) || !isUnmodifiedVariable(variable)) return null;
    seen = new Set(seen);
    seen.add(variable);
    const def = valueDefs(variable)[0];
    if (def.type === "FunctionName" && def.node.type === "FunctionDeclaration") {
      return { fn: def.node, context: ownerContext };
    }
    if (
      def.type === "Variable" &&
      def.parent?.kind === "const" &&
      def.node.id.type === "Identifier" &&
      def.node.init
    ) {
      return resolveCalleeTarget(def.node.init, ownerContext, seen);
    }
    if (def.type !== "ImportBinding") return null;
    const source = staticImportSource(def);
    const exportName =
      def.node.type === "ImportSpecifier"
        ? (def.node.imported.name ?? def.node.imported.value)
        : def.node.type === "ImportDefaultSpecifier"
          ? "default"
          : null;
    const sources = source && exportName ? getSources(ownerContext) : null;
    if (!sources) return null;
    return resolveExported(
      sources.resolve(source, ownerContext.filename),
      exportName,
      sources,
      seen,
    );
  }

  function resolveNamespaceMember(member, ownerContext, seen) {
    const object = unwrapExpression(member.object);
    if (object?.type !== "Identifier") return null;
    const key =
      !member.computed && member.property.type === "Identifier"
        ? member.property.name
        : literalString(member.property);
    if (key === null) return null;
    const variable = resolveVariable(object, ownerContext);
    if (!variable || !isUnmodifiedVariable(variable)) return null;
    const def = valueDefs(variable)[0];
    if (def.type !== "ImportBinding" || def.node.type !== "ImportNamespaceSpecifier") return null;
    const source = staticImportSource(def);
    const sources = source ? getSources(ownerContext) : null;
    if (!sources) return null;
    const resolved = resolveExported(
      sources.resolve(source, ownerContext.filename),
      key,
      sources,
      seen,
    );
    return resolved && { ...resolved, displayName: `${object.name}.${key}` };
  }

  function resolveCalleeTarget(node, ownerContext, seen = new Set()) {
    node = unwrapExpression(node);
    if (isFunction(node)) {
      return { fn: node, context: ownerContext, displayName: node.id?.name || "<anonymous>" };
    }
    if (node?.type === "Identifier") {
      const resolved = resolveIdentifier(node, ownerContext, seen);
      return resolved && { ...resolved, displayName: node.name };
    }
    if (node?.type === "MemberExpression") return resolveNamespaceMember(node, ownerContext, seen);
    return null;
  }

  return resolveCalleeTarget;
}

module.exports = { createHelperCalleeResolver };
