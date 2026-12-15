use super::{RepoPath, ScopeSpec, is_typescript_declaration_file, parsed_scope_path};

pub(super) fn audited(file: &RepoPath, scopes: &[ScopeSpec]) -> bool {
    !is_typescript_declaration_file(file.as_str())
        && scopes.iter().any(|scope| {
            parsed_scope_path(&scope.path).is_some_and(|scope_path| scope_path.contains(file))
        })
}

pub(super) fn file_extension(rel: &str) -> &str {
    match rel.rfind('.') {
        Some(i) => &rel[i..],
        None => "",
    }
}
