"use strict";
const { patternToRegExp } = require("./async-patterns");
const { BUN } = require("./test-modules");

const { propertyName, memberPropertyName, logicalCall, literalString } = require("./logical-call");
const { unwrapSequence } = require("./async-ast");
const { collectPatternNames } = require("./ast-pattern-names");
const {
  expressionName,
  frameworkBindingModule,
  frameworkBindingOpaque,
  bunExport,
  isFrameworkBinding,
} = require("./module-mock-framework");

const MODULE_MOCK_METHODS = new Set([
  "module",
  "doMock",
  "doUnmock",
  "importMock",
  "mock",
  "setMock",
  "unmock",
  "unstable_mockModule",
]);
const PRESERVE_METHODS = new Set(["module", "mock", "doMock", "unstable_mockModule"]);
const DEFAULT_INTERNAL_SPECIFIERS = ["./**", "../**", "/**"];

function normalizeFilename(filename) {
  return filename.replace(/\\/g, "/");
}

function repoRelativeFilename(filename) {
  const cwd = normalizeFilename(process.cwd());
  const normalized = normalizeFilename(filename);
  return normalized.startsWith(`${cwd}/`) ? normalized.slice(cwd.length + 1) : normalized;
}

// Only compiled configuration survives a file. Never retain filenames or matches.
const optionPatterns = new WeakMap();

function stringMatches(value, patterns, options) {
  if (!patterns.length) return false;
  let compiled = optionPatterns.get(options);
  if (!compiled && options) {
    compiled = new Map();
    optionPatterns.set(options, compiled);
  }
  return patterns.some((pattern) => {
    if (!compiled) return patternToRegExp(pattern)?.test(value);
    if (!compiled.has(pattern)) compiled.set(pattern, patternToRegExp(pattern));
    return compiled.get(pattern)?.test(value);
  });
}

function shouldCheckFile(filename, options) {
  const checked = options?.checkedPathPatterns ?? [];
  if (checked.length === 0) return false;
  const file = repoRelativeFilename(filename);
  return (
    stringMatches(file, checked, options) &&
    !stringMatches(file, options.allowedPathPatterns ?? [], options)
  );
}

function pathAllowed(filename, options) {
  const file = repoRelativeFilename(filename);
  const include = options.includePathPatterns ?? [];
  const exclude = options.excludePathPatterns ?? [];
  return (
    (include.length === 0 || stringMatches(file, include, options)) &&
    !stringMatches(file, exclude, options)
  );
}

function isInternalSpecifier(specifier, options) {
  return stringMatches(
    specifier,
    options.internalSpecifiers ?? DEFAULT_INTERNAL_SPECIFIERS,
    options,
  );
}

function moduleMockSpecifierArgument(node) {
  const direct = literalString(node);
  if (direct !== null) return { dynamic: false, specifier: direct };
  if (node?.type === "ImportExpression") {
    const specifier = literalString(node.source);
    return specifier === null ? { dynamic: true } : { dynamic: false, specifier };
  }
  if (node?.type === "CallExpression" && node.callee.type === "Import") {
    const specifier = literalString(node.arguments[0]);
    return specifier === null ? { dynamic: true } : { dynamic: false, specifier };
  }
  return { dynamic: true };
}

function frameworkMock(object, method, context) {
  if (method === "module")
    return bunExport(object, context, "mock")
      ? { framework: BUN, method, namespace: expressionName(object) }
      : null;
  if (!isFrameworkBinding(object, context)) return null;
  const framework = frameworkBindingModule(object, context);
  return { framework, method, namespace: expressionName(object) };
}

function isModuleMockMemberCall(node, context) {
  const callee = unwrapSequence(node.callee);
  if (callee?.type !== "MemberExpression") return false;
  const method = memberPropertyName(callee);
  if (!MODULE_MOCK_METHODS.has(method)) return false;
  const mock = frameworkMock(callee.object, method, context);
  if (mock) return mock;
  return method !== "module" && frameworkBindingOpaque(callee.object, context)
    ? { unanalyzable: true, method }
    : false;
}

function isPreserveMockCall(node, context) {
  const mock = isModuleMockMemberCall(node, context);
  return mock && PRESERVE_METHODS.has(mock.method) ? mock : false;
}

function importSpecifierName(specifier) {
  const imported = specifier.imported;
  if (!imported) return null;
  return imported.type === "Literal" ? String(imported.value) : imported.name;
}

module.exports = {
  frameworkMock,
  PRESERVE_METHODS,
  collectPatternNames,
  expressionName,
  frameworkBindingModule,
  importSpecifierName,
  isFrameworkBinding,
  isInternalSpecifier,
  isModuleMockMemberCall,
  memberPropertyName,
  isPreserveMockCall,
  literalString,
  logicalCall,
  moduleMockSpecifierArgument,
  pathAllowed,
  propertyName,
  repoRelativeFilename,
  shouldCheckFile,
  stringMatches,
};
