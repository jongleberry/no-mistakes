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
    "_stream_duplex",
    "_stream_passthrough",
    "_stream_readable",
    "_stream_transform",
    "_stream_wrap",
    "_stream_writable",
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

/// Exact bare-importable Node.js built-in subpaths (`require("node:module").builtinModules`
/// entries containing `/` without a `node:` prefix). `node:test/reporters` is `node:`-only.
const NODE_BUILTIN_SUBPATHS: &[&str] = &[
    "assert/strict",
    "dns/promises",
    "fs/promises",
    "inspector/promises",
    "path/posix",
    "path/win32",
    "readline/promises",
    "stream/consumers",
    "stream/promises",
    "stream/web",
    "timers/promises",
    "util/types",
];

pub fn is_bare_node_builtin(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.ends_with('/') || name.contains("//") {
        return false;
    }
    let module = name.split('/').next().unwrap_or(name);
    NODE_BUILTIN_MODULES.contains(&module)
}

fn is_exact_bare_node_builtin(name: &str) -> bool {
    NODE_BUILTIN_MODULES.contains(&name) || NODE_BUILTIN_SUBPATHS.contains(&name)
}

/// Returns the alternate `node:` or bare spelling when `specifier` names an exact
/// bare-importable Node.js built-in module or subpath, or `None` for npm packages,
/// userland subpaths (`process/browser`, `punycode/`), and `node:`-only built-ins
/// (`node:test`, `node:test/reporters`, `node:sqlite`).
pub fn alternate_node_builtin_specifier(specifier: &str) -> Option<String> {
    if let Some(bare) = specifier.strip_prefix("node:") {
        is_exact_bare_node_builtin(bare).then(|| bare.to_string())
    } else {
        is_exact_bare_node_builtin(specifier).then(|| format!("node:{specifier}"))
    }
}
