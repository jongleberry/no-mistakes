use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::{collections::HashSet, path::Path};

pub const RULE_ID: &str = "file-extension-policy";

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ScopeSpec {
    pub path: String,
    pub banned_extensions: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub allowlist: Vec<String>,
    pub scopes: Vec<ScopeSpec>,
}

pub fn escaping_scope_findings(opts: &Options, config_file: &str) -> Vec<RuleFinding> {
    opts.scopes
        .iter()
        .filter(|scope| parsed_scope_path(&scope.path).is_none())
        .map(|scope| {
            let display = RepoPath::slash_os_display(Path::new(&scope.path));
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: config_file.to_string(),
                line: 1,
                message: format!("{display}: configured root escapes the repository"),
                import: None,
                target: Some(display.to_string()),
            }
        })
        .collect()
}

pub fn check_file(
    path: &Path,
    root: &Path,
    allowlist: &HashSet<&str>,
    scopes: &[ScopeSpec],
) -> Vec<RuleFinding> {
    let Ok(rel) = RepoPath::from_os_path(root, path) else {
        return Vec::new();
    };
    let rel_str = rel.as_str();

    if allowlist.contains(rel_str) {
        return Vec::new();
    }

    // Skip TypeScript declaration files
    if is_typescript_declaration_file(rel_str) {
        return Vec::new();
    }

    let ext = file_extension(rel_str);

    for scope in scopes {
        // `./src` and `src/../src` are the same prefix as `src`. An escaping
        // scope is one config finding from `scan`, not a hit on each file.
        let Some(scope_path) = parsed_scope_path(&scope.path) else {
            continue;
        };
        if !scope_path.contains(&rel) {
            continue;
        }
        if let Some(ext) = banned_extension(rel_str, ext, &scope.banned_extensions) {
            return vec![RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel_str.to_string(),
                line: 1,
                message: format!(
                    "{rel_str}: file uses the {ext} extension, which scope `{}` bans; use an extension other than {}, or add the file to `allowlist`",
                    scope.path,
                    scope.banned_extensions.join(", ")
                ),
                import: None,
                target: Some(ext.to_string()),
            }];
        }
    }
    Vec::new()
}

/// The banned entry the file has: its last extension, or else a compound entry
/// such as `.test.js` that its file name ends with.
fn banned_extension<'a>(rel: &'a str, ext: &'a str, banned: &'a [String]) -> Option<&'a str> {
    if banned.iter().any(|entry| entry == ext) {
        return Some(ext);
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    banned
        .iter()
        .map(String::as_str)
        .find(|entry| entry.starts_with('.') && entry[1..].contains('.') && name.ends_with(entry))
}

fn parsed_scope_path(path: &str) -> Option<RepoPath> {
    RepoPath::parse(path.trim_start_matches('/')).ok()
}

fn is_typescript_declaration_file(rel: &str) -> bool {
    rel.ends_with(".d.ts") || rel.ends_with(".d.mts") || rel.ends_with(".d.cts")
}

pub fn audited(file: &RepoPath, scopes: &[ScopeSpec]) -> bool {
    !is_typescript_declaration_file(file.as_str())
        && scopes.iter().any(|scope| {
            parsed_scope_path(&scope.path).is_some_and(|scope_path| scope_path.contains(file))
        })
}

fn file_extension(rel: &str) -> &str {
    match rel.rfind('.') {
        Some(i) => &rel[i..],
        None => "",
    }
}

#[cfg(test)]
mod tests;
