"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isLocalRequire } = require("./async-target-bindings");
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
function targetMatchesSource(target, actualSource) {
  if (sourcesMatch(target.source, actualSource)) return true;
  if (!target.includeSubpaths || typeof actualSource !== "string") return false;
  return actualSource
    .split("/")
    .slice(0, -1)
    .some((_, index, parts) => sourcesMatch(target.source, parts.slice(0, index + 1).join("/")));
}

function requireCallSource(node, context) {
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
  return literalString(unwrapExpression(expression.arguments?.[0]));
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
  sourcesMatch,
  targetMatchesSource,
};
