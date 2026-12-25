"use strict";

const path = require("node:path");
const { importBinding, propName, unwrap } = require("./postgres-held-client-straight-facts");

const SCRIPT_EXTENSIONS = /\.(?:[cm]?[tj]sx?)$/;

function stripExt(value) {
  return value.replace(SCRIPT_EXTENSIONS, "").replace(/\/index$/, "");
}

function normalizePosix(value) {
  return String(value || "").replace(/\\/g, "/");
}

function matchesModule(specifier, configured, filename) {
  if (!specifier || !configured) return false;
  if (specifier === configured) return true;
  const cleanConfigured = configured.replace(/^\.\//, "");
  if (specifier.startsWith("./") || specifier.startsWith("../")) {
    if (!filename) return stripExt(specifier.replace(/^\.\//, "")) === stripExt(cleanConfigured);
    const dir = path.posix.dirname(normalizePosix(filename));
    const resolved = stripExt(path.posix.normalize(path.posix.join(dir, specifier)));
    const target = stripExt(cleanConfigured);
    return resolved === target || resolved.endsWith(`/${target}`);
  }
  return false;
}

function calleeModuleExport(callee, imports, context) {
  const value = unwrap(callee);
  if (value?.type === "Identifier") {
    const binding = importBinding(value, imports, context);
    return binding ? { source: binding.source, exported: binding.imported } : null;
  }
  if (value?.type !== "MemberExpression" || value.optional) return null;
  const member = propName(value);
  const binding = importBinding(value.object, imports, context);
  if (!member || !binding || (binding.kind !== "namespace" && binding.kind !== "default")) {
    return null;
  }
  return { source: binding.source, exported: member };
}

function matchConfiguredCallee(call, entries, imports, context) {
  if (!entries?.length || call.optional) return null;
  const target = calleeModuleExport(call.callee, imports, context);
  if (!target) return null;
  return (
    entries.find(
      (entry) =>
        entry.export === target.exported &&
        matchesModule(target.source, entry.module, context.filename),
    ) ?? null
  );
}

module.exports = { matchConfiguredCallee };
