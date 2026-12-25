"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isLocalRequire } = require("./async-target-bindings");
const { requirePatterns } = require("./async-patterns");
const { foldString } = require("./folded-string");
const { literalString } = require("./logical-call");

const BARE_NODE_BUILTINS = new Set([
  "_http_agent",
  "_http_client",
  "_http_common",
  "_http_incoming",
  "_http_outgoing",
  "_http_server",
  "_stream_duplex",
  "_stream_passthrough",
  "_stream_readable",
  "_stream_transform",
  "_stream_wrap",
  "_stream_writable",
  "_tls_common",
  "_tls_wrap",
  "assert",
  "assert/strict",
  "async_hooks",
  "buffer",
  "child_process",
  "cluster",
  "console",
  "constants",
  "crypto",
  "dgram",
  "diagnostics_channel",
  "dns",
  "dns/promises",
  "domain",
  "events",
  "fs",
  "fs/promises",
  "http",
  "http2",
  "https",
  "inspector",
  "inspector/promises",
  "module",
  "net",
  "os",
  "path",
  "path/posix",
  "path/win32",
  "perf_hooks",
  "process",
  "punycode",
  "querystring",
  "readline",
  "readline/promises",
  "repl",
  "stream",
  "stream/consumers",
  "stream/promises",
  "stream/web",
  "string_decoder",
  "sys",
  "timers",
  "timers/promises",
  "tls",
  "trace_events",
  "tty",
  "url",
  "util",
  "util/types",
  "v8",
  "vm",
  "wasi",
  "worker_threads",
  "zlib",
]);

function isBareNodeBuiltin(specifier) {
  return BARE_NODE_BUILTINS.has(specifier);
}

function sourcesMatch(targetSource, actualSource) {
  if (targetSource === actualSource) return true;
  if (typeof targetSource !== "string" || typeof actualSource !== "string") return false;
  if (actualSource.startsWith("node:")) {
    const bare = actualSource.slice(5);
    return targetSource === bare && isBareNodeBuiltin(bare);
  }
  if (targetSource.startsWith("node:")) {
    const bare = targetSource.slice(5);
    return actualSource === bare && isBareNodeBuiltin(bare);
  }
  return false;
}

// With includeSubpaths, `pkg` also covers `pkg/sub`, never `pkg-other`.
// Returns null for a target that names no module. `source` also matches the
// `node:` spelling of a built-in; `sourcePattern` reads the specifier as written.
function sourceMatcher(target, index) {
  let matches;
  if (target.sourcePattern !== undefined) {
    const label = `restricted-api-usage targets[${index}].sourcePattern`;
    const [regex] = requirePatterns([target.sourcePattern], label);
    matches = (specifier) => regex.test(specifier);
  } else if (target.source !== undefined) {
    matches = (specifier) => sourcesMatch(target.source, specifier);
  } else {
    return null;
  }
  if (!target.includeSubpaths) return matches;
  return (specifier) =>
    matches(specifier) ||
    specifier
      .split("/")
      .slice(0, -1)
      .some((_, position, parts) => matches(parts.slice(0, position + 1).join("/")));
}

// A string literal, or with `foldConstants` any specifier this file fully spells.
function specifierValue(node, context, foldConstants) {
  if (!foldConstants) return literalString(unwrapExpression(node));
  const value = node ? foldString(node, context) : null;
  return typeof value === "string" ? value : null;
}

function requireCallSource(node, context, foldConstants = false) {
  const expression = unwrapSequence(node);
  if (expression?.type !== "CallExpression") return null;
  const callee = unwrapSequence(expression.callee);
  if (
    callee?.type !== "Identifier" ||
    callee.name !== "require" ||
    isLocalRequire(callee, context)
  ) {
    return null;
  }
  return specifierValue(expression.arguments?.[0], context, foldConstants);
}

function importEqualsBinding(node, includeTypeImports) {
  if (node?.type !== "TSImportEqualsDeclaration") return null;
  const typeOnly = node.importKind === "type";
  if (typeOnly && !includeTypeImports) return null;
  const ref = node.moduleReference;
  if (ref?.type !== "TSExternalModuleReference") return null;
  const source = literalString(unwrapExpression(ref.expression));
  return source === null ? null : { source, name: null, typeOnly };
}

module.exports = {
  BARE_NODE_BUILTINS,
  importEqualsBinding,
  isBareNodeBuiltin,
  requireCallSource,
  sourceMatcher,
  sourcesMatch,
  specifierValue,
};
