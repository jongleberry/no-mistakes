use super::ScopeScan;
use no_mistakes_ts_facts::env_reads;
use no_mistakes_ts_facts::node_builtins::alternate_node_builtin_specifier;
use std::path::Path;

pub(crate) fn scan_js(path: &str, source: &str, scan: &mut ScopeScan) {
    let reads = env_reads::collect(Path::new(path), source);
    if reads.unparseable {
        scan.hide(format!("tracked file `{path}` cannot be parsed, so environment readers cannot be proven absent"));
    }
    for name in reads.names {
        scan.reader(name);
    }
    if reads.unknown {
        scan.hide(format!(
            "tracked file `{path}` uses dynamic or whole-process environment access"
        ));
    }
    if reads.unbounded_import {
        scan.hide(format!(
            "tracked file `{path}` imports a module through a non-literal specifier, so environment readers cannot be proven absent"
        ));
    }
    for specifier in &reads.specifiers {
        scan_js_import(path, specifier, scan);
    }
}

fn scan_js_import(path: &str, specifier: &str, scan: &mut ScopeScan) {
    let bare = specifier.strip_prefix("node:").unwrap_or(specifier);
    let root = bare.split('/').next().unwrap_or(bare);
    if matches!(root, "child_process" | "worker_threads" | "cluster") {
        scan.hide(format!(
            "tracked file `{path}` uses `{root}`, which passes the environment to child processes or workers outside visible code"
        ));
    } else if !specifier.starts_with("node:")
        && alternate_node_builtin_specifier(specifier).is_none()
    {
        scan.hide(format!(
            "tracked file `{path}` imports `{specifier}`, which is not a Node.js built-in module, so it may read environment variables outside visible code"
        ));
    }
}
