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
  "_tls_common",
  "_tls_wrap",
  "assert",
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
  "domain",
  "events",
  "fs",
  "http",
  "http2",
  "https",
  "inspector",
  "module",
  "net",
  "os",
  "path",
  "perf_hooks",
  "process",
  "punycode",
  "querystring",
  "readline",
  "repl",
  "stream",
  "string_decoder",
  "sys",
  "timers",
  "tls",
  "trace_events",
  "tty",
  "url",
  "util",
  "v8",
  "vm",
  "wasi",
  "worker_threads",
  "zlib",
]);

function isBareNodeBuiltin(specifier) {
  if (specifier.endsWith("/") || specifier.includes("//")) return false;
  return BARE_NODE_BUILTINS.has(specifier.split("/")[0]);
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
  importEqualsBinding,
  isBareNodeBuiltin,
  requireCallSource,
  sourcesMatch,
};
