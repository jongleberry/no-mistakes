use no_mistakes_rule_kernel::{
    finding::RuleFinding, paths::relative_slash_path, validate_options::ConfigPath,
};
use std::path::Path;

pub const RULE_ID: &str = "package-json-no-exact-versions";

#[rustfmt::skip]
const DEP_FIELDS: &[&str] = &["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"];

pub fn check_package_json_value(
    path: &Path,
    root: &Path,
    json: &serde_json::Value,
    key_line: &dyn Fn(&ConfigPath) -> Option<usize>,
    is_allowed_package: &dyn Fn(&str) -> bool,
) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    let mut findings = Vec::new();
    let top = ConfigPath::default();
    for field in DEP_FIELDS {
        let Some(deps) = json.get(field).and_then(|value| value.as_object()) else {
            continue;
        };
        let mut sorted: Vec<_> = deps.iter().collect();
        sorted.sort_by_key(|(name, _)| name.as_str());
        for (name, value) in sorted {
            if is_allowed_package(name) {
                continue;
            }
            let spec = value.as_str().unwrap_or("");
            if is_exact_specifier(spec) {
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: file.clone(),
                    line: key_line(&top.clone().key(*field).key(name)).unwrap_or(1),
                    message: format!(
                        "{file}: \"{name}\": \"{spec}\" in {field} is an exact version; use a semver range so compatible updates can be selected"
                    ),
                    import: None,
                    target: Some(name.clone()),
                });
            }
        }
    }
    findings
}

fn is_exact_specifier(spec: &str) -> bool {
    if let Some(alias) = spec.strip_prefix("npm:") {
        return is_exact_version(alias_version(alias));
    }
    is_exact_version(spec)
}

fn alias_version(alias: &str) -> &str {
    let Some(index) = alias.rfind('@') else {
        return "";
    };
    if index == 0 || index + 1 == alias.len() {
        return "";
    }
    &alias[index + 1..]
}

fn is_exact_version(spec: &str) -> bool {
    let spec = spec.trim();
    let version = spec.strip_prefix('=').unwrap_or(spec);
    nodejs_semver::Version::parse(version).is_ok()
}

#[cfg(test)]
mod tests;
