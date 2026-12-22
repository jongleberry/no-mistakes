"use strict";

const { posix } = require("node:path");
const { resolveVariable } = require("./async-target-bindings");
const {
  referenceBinding,
  resolveImportTarget,
  scopeContext,
  typeArgParams,
} = require("./test-no-typed-enqueue-fake-helpers");
const {
  LOCAL_SIGNATURE,
  importTypeTarget,
  indexedAccessKey,
  resolveIndexedAccessModule,
  unwrapNonNullable,
  unwrapParenthesizedType,
} = require("./test-no-typed-enqueue-fake-types");

// The final name of a `typeof a.b.name` query whose root the file never binds.
function ambientExportName(node, sourceCode) {
  let root = node;
  while (root?.type === "TSQualifiedName") root = root.left;
  if (root?.type !== "Identifier" || root.name === "this") return null;
  if (resolveVariable(root, scopeContext(sourceCode))?.defs.length) return null;
  return node.type === "TSQualifiedName" ? node.right.name : node.name;
}

function enqueueTargets(sourceCode, exportMatcher, moduleGlobs) {
  const matchesModule = (moduleName) =>
    typeof moduleName === "string" &&
    moduleGlobs.some((glob) => posix.matchesGlob(moduleName, glob));

  function matchesTarget(node) {
    const target =
      node?.type === "TSImportType"
        ? importTypeTarget(node)
        : resolveImportTarget(node, sourceCode);
    return (
      Boolean(target) &&
      (!exportMatcher || exportMatcher.test(target.name)) &&
      (moduleGlobs.length === 0 || matchesModule(target.module))
    );
  }

  // An ambient name has no module to test, so like an unfollowed indexed
  // access it matches on the name alone.
  function matchesAmbient(node) {
    const name = exportMatcher && ambientExportName(node, sourceCode);
    return Boolean(name) && exportMatcher.test(name);
  }

  function matchesIndexedAccess(typeNode) {
    const key = indexedAccessKey(typeNode);
    if (key === null) return false;
    if (exportMatcher && !exportMatcher.test(key)) return false;
    if (moduleGlobs.length === 0) return Boolean(exportMatcher);
    const resolved = resolveIndexedAccessModule(typeNode.objectType, key, sourceCode);
    if (resolved === LOCAL_SIGNATURE) return false;
    return resolved !== null ? resolved.some(matchesModule) : Boolean(exportMatcher);
  }

  function matchesEnqueueType(typeNode) {
    const inner = unwrapNonNullable(typeNode, sourceCode);
    if (inner?.type === "TSTypeQuery") {
      return matchesTarget(inner.exprName) || matchesAmbient(inner.exprName);
    }
    if (inner?.type === "TSImportType") return matchesTarget(inner);
    return inner?.type === "TSIndexedAccessType" && matchesIndexedAccess(inner);
  }

  function matchesParameters(typeNode) {
    const inner = unwrapParenthesizedType(typeNode);
    const typeName = inner?.type === "TSTypeReference" ? inner.typeName : null;
    if (
      typeName?.type !== "Identifier" ||
      typeName.name !== "Parameters" ||
      referenceBinding(typeName, sourceCode)?.defs.length
    ) {
      return false;
    }
    const args = typeArgParams(inner);
    return args?.length === 1 && matchesEnqueueType(args[0]);
  }

  function hasTypedEnqueueArg(params) {
    return Boolean(
      params?.some(
        (param) =>
          matchesEnqueueType(param) ||
          matchesParameters(param) ||
          (param?.type === "TSFunctionType" &&
            param.params.some((arg) => matchesParameters(arg.typeAnnotation?.typeAnnotation))),
      ),
    );
  }

  return { matchesTarget, hasTypedEnqueueArg };
}

module.exports = { enqueueTargets };
