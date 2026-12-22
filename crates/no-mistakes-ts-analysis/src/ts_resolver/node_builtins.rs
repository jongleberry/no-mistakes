/// Node's bare-importable built-in module names (`"fs"`, `"child_process"`, etc.),
/// which may also be written with a `node:` prefix (`"node:fs"`).
/// `node:`-only built-ins (`"node:test"`, `"node:sqlite"`, `"node:sea"`, `"node:ffi"`)
/// are intentionally excluded here so bare npm packages (`"test"`, `"sqlite"`) are
/// never misclassified as Node built-ins.
const NODE_BUILTIN_MODULES: &[&str] = &[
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
];

pub fn is_bare_node_builtin(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.ends_with('/') || name.contains("//") {
        return false;
    }
    let module = name.split('/').next().unwrap_or(name);
    NODE_BUILTIN_MODULES.contains(&module)
}

/// Returns the alternate `node:` or bare spelling when `specifier` names a
/// bare-importable Node.js built-in module, or `None` for packages and
/// `node:`-only built-ins (`node:test`, `node:sqlite`).
pub fn alternate_node_builtin_specifier(specifier: &str) -> Option<String> {
    if let Some(bare) = specifier.strip_prefix("node:") {
        is_bare_node_builtin(bare).then(|| bare.to_string())
    } else {
        is_bare_node_builtin(specifier).then(|| format!("node:{specifier}"))
    }
}
