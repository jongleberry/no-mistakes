"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { collectPatternNames } = require("./ast-pattern-names");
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
      if (decl?.type === "FunctionDeclaration" && decl.id) matches.push({ local: decl.id });
      else if (isFunction(decl)) matches.push({ fn: decl, context });
      else if (decl?.type === "Identifier") matches.push({ local: decl });
      else matches.push({ unsupported: true });
    }
    if (stmt.type !== "ExportNamedDeclaration" || stmt.exportKind === "type") continue;
    const decl = stmt.declaration;
    if (exportName !== "default" && decl) {
      if (decl.type === "FunctionDeclaration" && decl.id?.name === exportName) {
        matches.push({ local: decl.id });
      } else if (decl.type === "VariableDeclaration") {
        for (const item of decl.declarations) {
          if (item.id.type === "Identifier" && item.id.name === exportName) {
            matches.push({ local: item.id });
          } else if (collectPatternNames(item.id).has(exportName)) {
            matches.push({ unsupported: true });
          }
        }
      } else if (decl.id?.name === exportName && decl.type !== "TSDeclareFunction") {
        matches.push({ unsupported: true });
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
  const exportCache = new Map();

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
    if (!filename || DECLARATION_FILE.test(filename)) return { target: null, bounded: false };
    const visitKey = `${filename}\0${exportName}`;
    if (seen.size >= MAX_EXPORT_DEPTH || seen.has(visitKey)) return { target: null, bounded: true };
    if (exportCache.has(visitKey)) return { target: exportCache.get(visitKey), bounded: false };
    seen.add(visitKey);
    const source = sources.load(filename);
    if (!source) return { target: null, bounded: false };
    const matches = collectExportMatches(source.ast.body, exportName, source.context);
    let outcome;
    if (matches.length === 1) {
      const match = matches[0];
      if (match.unsupported) outcome = { target: null, bounded: false };
      else if (match.fn)
        outcome = { target: { fn: match.fn, context: match.context }, bounded: false };
      else if (match.reexportSource) {
        outcome = resolveExported(
          sources.resolve(match.reexportSource, filename),
          match.reexportName,
          sources,
          seen,
        );
      } else {
        outcome = resolveIdentifier(match.local, source.context, seen);
      }
    } else if (matches.length > 1 || exportName === "default") {
      outcome = { target: null, bounded: false };
    } else {
      const unique = new Map();
      let bounded = false;
      for (const stmt of source.ast.body) {
        if (stmt.type !== "ExportAllDeclaration" || stmt.exportKind === "type" || stmt.exported) {
          continue;
        }
        const branch = resolveExported(
          sources.resolve(stmt.source.value, filename),
          exportName,
          sources,
          new Set(seen),
        );
        if (branch.bounded) bounded = true;
        if (branch.target) unique.set(branch.target.fn, branch.target);
      }
      outcome = { target: unique.size === 1 ? [...unique.values()][0] : null, bounded };
    }
    if (!outcome.bounded) exportCache.set(visitKey, outcome.target);
    return outcome;
  }

  function resolveIdentifier(id, ownerContext, seen) {
    const variable = resolveVariable(id, ownerContext);
    if (!variable || seen.has(variable) || !isUnmodifiedVariable(variable)) {
      return { target: null, bounded: Boolean(variable && seen.has(variable)) };
    }
    seen = new Set(seen);
    seen.add(variable);
    const def = valueDefs(variable)[0];
    if (def.type === "FunctionName" && def.node.type === "FunctionDeclaration") {
      return { target: { fn: def.node, context: ownerContext }, bounded: false };
    }
    if (
      def.type === "Variable" &&
      def.parent?.kind === "const" &&
      def.node.id.type === "Identifier" &&
      def.node.init
    ) {
      return resolveCalleeOutcome(def.node.init, ownerContext, seen);
    }
    if (def.type !== "ImportBinding") return { target: null, bounded: false };
    const source = staticImportSource(def);
    const exportName =
      def.node.type === "ImportSpecifier"
        ? (def.node.imported.name ?? def.node.imported.value)
        : def.node.type === "ImportDefaultSpecifier"
          ? "default"
          : null;
    const sources = source && exportName ? getSources(ownerContext) : null;
    if (!sources) return { target: null, bounded: false };
    return resolveExported(
      sources.resolve(source, ownerContext.filename),
      exportName,
      sources,
      seen,
    );
  }

  function resolveNamespaceMember(member, ownerContext, seen) {
    const object = unwrapExpression(member.object);
    if (object?.type !== "Identifier") return { target: null, bounded: false };
    const key =
      !member.computed && member.property.type === "Identifier"
        ? member.property.name
        : literalString(member.property);
    if (key === null) return { target: null, bounded: false };
    const variable = resolveVariable(object, ownerContext);
    if (!variable || !isUnmodifiedVariable(variable)) return { target: null, bounded: false };
    const def = valueDefs(variable)[0];
    if (def.type !== "ImportBinding" || def.node.type !== "ImportNamespaceSpecifier") {
      return { target: null, bounded: false };
    }
    const source = staticImportSource(def);
    const sources = source ? getSources(ownerContext) : null;
    if (!sources) return { target: null, bounded: false };
    const outcome = resolveExported(
      sources.resolve(source, ownerContext.filename),
      key,
      sources,
      seen,
    );
    return {
      target: outcome.target && { ...outcome.target, displayName: `${object.name}.${key}` },
      bounded: outcome.bounded,
    };
  }

  function resolveCalleeOutcome(node, ownerContext, seen = new Set()) {
    node = unwrapExpression(node);
    if (isFunction(node)) {
      return {
        target: { fn: node, context: ownerContext, displayName: node.id?.name || "<anonymous>" },
        bounded: false,
      };
    }
    if (node?.type === "Identifier") {
      const outcome = resolveIdentifier(node, ownerContext, seen);
      return {
        target: outcome.target && { ...outcome.target, displayName: node.name },
        bounded: outcome.bounded,
      };
    }
    if (node?.type === "MemberExpression") return resolveNamespaceMember(node, ownerContext, seen);
    return { target: null, bounded: false };
  }

  return (node, ownerContext) => resolveCalleeOutcome(node, ownerContext).target;
}

module.exports = { createHelperCalleeResolver };
