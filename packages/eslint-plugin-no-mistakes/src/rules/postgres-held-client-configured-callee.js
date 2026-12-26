"use strict";

const path = require("node:path");
const { resolveRuntimeVariable } = require("./async-target-bindings");
const { importBinding, propName, unwrap } = require("./postgres-held-client-straight-facts");

const SCRIPT_EXTENSIONS = /\.(?:[cm]?[tj]sx?)$/;

function stripExt(value) {
  return value.replace(SCRIPT_EXTENSIONS, "").replace(/\/index$/, "");
}

function normalizePosix(value) {
  return String(value || "").replace(/\\/g, "/");
}

function isAbsolutePosix(value) {
  return value.startsWith("/") || /^[A-Za-z]:\//.test(value);
}

function resolvePosix(base, target) {
  if (isAbsolutePosix(target)) return path.posix.normalize(target);
  const root = base || "/";
  if (/^[A-Za-z]:\//.test(root)) {
    const drive = root.slice(0, 2);
    return `${drive}${path.posix.resolve(root.slice(2), target)}`;
  }
  return path.posix.resolve(root, target);
}

function isRelativeSpecifier(value) {
  return value.startsWith("./") || value.startsWith("../");
}

function matchesModule(specifier, configured, context, exactRelative) {
  if (!specifier || !configured) return false;
  if (exactRelative) {
    if (!isRelativeSpecifier(configured)) return specifier === configured;
    if (!isRelativeSpecifier(specifier)) return false;
    const filename = normalizePosix(context?.filename || "");
    if (!filename || filename === "<input>") {
      return (
        stripExt(path.posix.normalize(specifier)) === stripExt(path.posix.normalize(configured))
      );
    }
    const cwd = normalizePosix(context?.cwd || "");
    const filePath = resolvePosix(cwd, filename);
    const fileDir = path.posix.dirname(filePath);
    const resolvedImport = stripExt(resolvePosix(fileDir, specifier));
    const resolvedTarget = stripExt(resolvePosix(cwd, configured));
    return resolvedImport === resolvedTarget;
  }
  if (specifier === configured) return true;
  const cleanConfigured = configured.replace(/^\.\//, "");
  if (isRelativeSpecifier(specifier)) {
    const filename = context?.filename;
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

function matchConfiguredCallee(call, entries, imports, context, { exactRelative = false } = {}) {
  if (!entries?.length || call.optional) return null;
  const target = calleeModuleExport(call.callee, imports, context);
  if (!target) return null;
  return (
    entries.find(
      (entry) =>
        entry.export === target.exported &&
        matchesModule(target.source, entry.module, context, exactRelative),
    ) ?? null
  );
}

function bindingVariable(node, context) {
  const id = unwrap(node);
  return id?.type === "Identifier" && context ? resolveRuntimeVariable(id, context) : null;
}

function holdsForIdentifier(holds, node, context) {
  const id = unwrap(node);
  if (id?.type !== "Identifier") return [];
  const variable = context ? resolveRuntimeVariable(id, context) : null;
  if (variable) return holds.filter((hold) => hold.variable === variable);
  const matched = holds.filter((hold) => hold.name === id.name && !hold.variable);
  if (!matched.length) return [];
  const scopeId = matched[matched.length - 1].scopeId ?? 0;
  return matched.filter((hold) => (hold.scopeId ?? 0) === scopeId);
}

module.exports = { bindingVariable, holdsForIdentifier, matchConfiguredCallee };
