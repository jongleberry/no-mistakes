use no_mistakes_rule_kernel::{
    finding::RuleFinding, paths::relative_slash_path, validate_options::ConfigPath,
};
use std::{collections::BTreeSet, path::Path};

pub const RULE_ID: &str = "package-json-registry-only";

const BLOCKED_RESOLUTION_KEYS: &[&str] = &["tarball", "repo", "commit", "directory"];

const BLOCKED_PREFIXES: &[&str] = &[
    "git:",
    "git+ssh:",
    "git+https:",
    "github:",
    "bitbucket:",
    "gitlab:",
    "gist:",
    "http:",
    "https:",
    "file:",
    "link:",
    "portal:",
    "patch:",
];

#[rustfmt::skip]
const DEP_FIELDS: &[&str] = &["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"];

fn is_blocked_specifier(spec: &str) -> bool {
    if spec.starts_with("workspace:") || spec.starts_with("catalog:") {
        return false;
    }
    if let Some(rest) = spec.strip_prefix("npm:") {
        if let Some(after_at) = rest.strip_prefix('@') {
            let version = after_at.find('@').map_or("", |i| &after_at[i + 1..]);
            return !version.is_empty() && is_blocked_specifier(version);
        }
        return is_blocked_specifier(rest.rfind('@').map_or(rest, |i| &rest[i + 1..]));
    }
    BLOCKED_PREFIXES.iter().any(|p| spec.starts_with(p))
        || (!spec.starts_with('@') && spec.contains('/'))
        || (spec.starts_with('@') && spec.splitn(3, '/').count() > 2)
}

pub fn check_package_json_value(
    path: &Path,
    root: &Path,
    json: &serde_json::Value,
    key_line: &dyn Fn(&ConfigPath) -> Option<usize>,
) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    let mut findings = Vec::new();
    let manifest = (file.as_str(), key_line);
    let top = ConfigPath::default();
    for field in DEP_FIELDS {
        if let Some(deps) = json.get(field).and_then(|v| v.as_object()) {
            check_dep_map(manifest, &top.clone().key(*field), deps, &mut findings);
        }
    }
    check_catalog_maps(manifest, &top, json, &mut findings);
    if let Some(workspaces) = json.get("workspaces") {
        check_catalog_maps(manifest, &top.key("workspaces"), workspaces, &mut findings);
    }
    findings
}

type Manifest<'a> = (&'a str, &'a dyn Fn(&ConfigPath) -> Option<usize>);

fn check_catalog_maps(
    manifest: Manifest<'_>,
    at: &ConfigPath,
    container: &serde_json::Value,
    findings: &mut Vec<RuleFinding>,
) {
    if let Some(catalog) = container.get("catalog").and_then(|v| v.as_object()) {
        check_dep_map(manifest, &at.clone().key("catalog"), catalog, findings);
    }
    if let Some(catalogs) = container.get("catalogs").and_then(|v| v.as_object()) {
        let mut sorted: Vec<_> = catalogs.iter().collect();
        sorted.sort_by_key(|(k, _)| k.as_str());
        for (name, group) in sorted {
            if let Some(deps) = group.as_object() {
                let group = at.clone().key("catalogs").key(name);
                check_dep_map(manifest, &group, deps, findings);
            }
        }
    }
}

fn check_dep_map(
    (file, key_line): Manifest<'_>,
    at: &ConfigPath,
    deps: &serde_json::Map<String, serde_json::Value>,
    findings: &mut Vec<RuleFinding>,
) {
    let mut sorted: Vec<_> = deps.iter().collect();
    sorted.sort_by_key(|(k, _)| k.as_str());
    for (dep, val) in sorted {
        let spec = val.as_str().unwrap_or("");
        if is_blocked_specifier(spec) {
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: file.to_string(),
                line: key_line(&at.clone().key(dep)).unwrap_or(1),
                message: format!(
                    "{file}: \"{dep}\": \"{spec}\" is not allowed \
                    (only npm registry / workspace: / catalog: / npm: aliases permitted)"
                ),
                import: None,
                target: Some(dep.clone()),
            });
        }
    }
}

/// `is_registry_tarball` accepts the `tarball` URLs that a registry serves. pnpm writes one
/// when the URL differs from the registry's usual path, as with GitHub Packages.
pub fn check_resolutions(
    file: String,
    mut pairs: Vec<(&serde_yaml::Value, &serde_yaml::Value)>,
    is_registry_tarball: impl Fn(&str) -> bool,
) -> Vec<RuleFinding> {
    if pairs.is_empty() {
        return Vec::new();
    }
    pairs.sort_by(|(a, _), (b, _)| a.as_str().unwrap_or("").cmp(b.as_str().unwrap_or("")));
    let mut findings = Vec::new();
    // The same key can appear in the env document and the project document.
    // One finding per key and blocked resolution; distinct resolutions stay.
    let mut seen = BTreeSet::new();
    for (key, pkg_val) in pairs {
        let pkg_name = key.as_str().unwrap_or("");
        let Some(resolution) = pkg_val.get("resolution") else {
            continue;
        };
        for &blocked_key in BLOCKED_RESOLUTION_KEYS {
            if let Some(value) = resolution.get(blocked_key) {
                if blocked_key == "tarball" && value.as_str().is_some_and(&is_registry_tarball) {
                    continue;
                }
                if !seen.insert((pkg_name.to_string(), blocked_key.to_string())) {
                    break;
                }
                findings.push(RuleFinding { causes: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: file.clone(),
                    line: 1,
                    message: format!(
                        "{file}: package \"{pkg_name}\" has a non-registry \
                        resolution ({blocked_key}) \u{2014} only npm registry packages are permitted"
                    ),
                    import: None,
                    target: Some(pkg_name.to_string()), uncovered_lines: Vec::new()
                });
                break;
            }
        }
    }
    findings
}

pub fn check_non_registry_entries(
    file: String,
    mut entries: Vec<(String, &'static str)>,
) -> Vec<RuleFinding> {
    if entries.is_empty() {
        return Vec::new();
    }
    entries.sort_by(|(a_pkg, a_reason), (b_pkg, b_reason)| {
        a_pkg.cmp(b_pkg).then(a_reason.cmp(b_reason))
    });
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    for (pkg_name, reason) in entries {
        if !seen.insert((pkg_name.clone(), reason)) {
            continue;
        }
        findings.push(RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line: 1,
            message: format!(
                "{file}: package \"{pkg_name}\" has a non-registry \
                resolution ({reason}) \u{2014} only npm registry packages are permitted"
            ),
            import: None,
            target: Some(pkg_name),
            uncovered_lines: Vec::new(),
        });
    }
    findings
}

#[cfg(test)]
mod tests;
