use super::{scan_expressions, scan_js, scan_python, scan_runs};
use crate::env_policy::unused::{shell, ScopeScan, TrackedFiles};
use crate::workflow_script_paths::action_manifest_paths;
use crate::workflow_script_paths::scripts::{scan_run_all, ScriptHitKind, WorkingDir};
use serde_yaml::Value;

pub(super) fn scan_file(
    path: &str,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
    dir: &WorkingDir,
) {
    if depth >= 5 {
        scan.hide(format!(
            "tracked file `{path}` exceeds the script analysis depth limit"
        ));
        return;
    }
    let Some(source) = host.read(path) else {
        scan.hide(format!(
            "invokes `{path}`, which is missing, unreadable, or not tracked"
        ));
        return;
    };
    scan.files.push((path.to_string(), source.clone()));
    if is_shell(path) {
        shell::scan_posix_script(&source, scan);
        for hit in scan_run_all(&source, None, dir.clone(), true) {
            match hit.kind {
                ScriptHitKind::Invocation { path, dir, .. } => {
                    scan_file(&path, host, scan, depth + 1, &dir);
                }
                ScriptHitKind::Unanalyzable { detail, .. } => scan.hide(detail),
            }
        }
    } else if is_js(path) {
        scan_js(path, &source, scan);
    } else if path.ends_with(".py") {
        scan_python(&source, scan);
    } else {
        scan.hide(format!(
            "invokes `{path}` in a language this check does not parse"
        ));
    }
}

pub(super) fn scan_uses(uses: &str, host: &dyn TrackedFiles, scan: &mut ScopeScan, depth: usize) {
    if depth >= 5 {
        scan.hide(format!(
            "nested action `{uses}` exceeds the analysis depth limit"
        ));
        return;
    }
    let Some(path) = uses.strip_prefix("./") else {
        scan.hide(format!("uses remote or opaque code `{uses}`, which can read any inherited environment variable"));
        return;
    };
    let (path, source, kind) = if path.starts_with(".github/workflows/") {
        let Some(source) = host.read(path) else {
            scan.hide(format!(
                "reusable workflow `{path}` is missing, unreadable, or not tracked"
            ));
            return;
        };
        (path.to_owned(), source, "reusable workflow")
    } else {
        let Some((manifest, source)) = local_action(uses, host) else {
            scan.hide(format!(
                "uses local action `{uses}`, but its tracked action.yml or action.yaml cannot be read"
            ));
            return;
        };
        (manifest, source, "local action")
    };
    scan.files.push((path.clone(), source.clone()));
    let Ok(value) = serde_yaml::from_str::<Value>(&source) else {
        scan.hide(format!("{kind} `{path}` cannot be parsed as YAML"));
        return;
    };
    scan_yaml_value(&value, host, scan, depth, &path);
}

fn local_action(uses: &str, host: &dyn TrackedFiles) -> Option<(String, std::sync::Arc<str>)> {
    let dir = crate::workflow_script_paths::normalize_local_uses(uses)?;
    action_manifest_paths(&dir)
        .into_iter()
        .find_map(|manifest| host.read(&manifest).map(|source| (manifest, source)))
}

fn scan_yaml_value(
    value: &Value,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
    path: &str,
) {
    scan_expressions(value, scan);
    let Some(mapping) = value.as_mapping() else {
        scan.hide(format!(
            "tracked workflow or action `{path}` is not a YAML mapping"
        ));
        return;
    };
    if let Some(runs) = mapping.get("runs").and_then(Value::as_mapping) {
        match runs.get("using").and_then(Value::as_str) {
            Some("composite") => scan_runs(mapping, value, host, scan, depth + 1, None),
            Some(using) if using.starts_with("node") => {
                let base = path
                    .rsplit_once('/')
                    .map(|(base, _)| base)
                    .unwrap_or_default();
                for entry in ["pre", "main", "post"] {
                    scan_js_entry(runs, entry, base, path, host, scan, depth);
                }
            }
            Some(using) => scan.hide(format!(
                "action `{path}` uses unsupported runtime `{using}`"
            )),
            None => scan.hide(format!("action `{path}` does not declare runs.using")),
        }
        return;
    }
    scan_runs(mapping, value, host, scan, depth + 1, None);
}

fn scan_js_entry(
    runs: &serde_yaml::Mapping,
    entry: &str,
    base: &str,
    path: &str,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
) {
    let Some(value) = runs.get(entry) else {
        if entry == "main" {
            scan.hide(format!(
                "JavaScript action `{path}` does not declare a literal runs.main"
            ));
        }
        return;
    };
    let Some(main) = value.as_str() else {
        scan.hide(format!(
            "JavaScript action `{path}` does not declare a literal runs.{entry}"
        ));
        return;
    };
    let raw = if base.is_empty() {
        main.to_string()
    } else {
        format!("{base}/{main}")
    };
    let Some(script) = crate::workflow_script_paths::scripts::resolve_rel_path("", &raw) else {
        scan.hide(format!(
            "JavaScript action `{path}` declares runs.{entry} outside the repository"
        ));
        return;
    };
    scan_file(
        &script,
        host,
        scan,
        depth + 1,
        &WorkingDir::Known(String::new()),
    );
}

fn is_shell(path: &str) -> bool {
    path.ends_with(".sh") || path.ends_with(".bash") || !path.contains('.')
}

fn is_js(path: &str) -> bool {
    [".js", ".mjs", ".cjs", ".ts", ".mts", ".cts"]
        .iter()
        .any(|extension| path.ends_with(extension))
}
