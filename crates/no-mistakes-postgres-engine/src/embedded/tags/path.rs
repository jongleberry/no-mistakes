//! Resolve static tag paths from the named export to the file's local binding.
use super::{from_configured_module, unwrap_ts_wrappers, Expression, TrustedSqlTag};
use oxc_ast::ast::IdentifierReference;

pub(crate) fn static_tag<'a>(
    mut expr: &'a Expression<'a>,
) -> Option<(&'a IdentifierReference<'a>, String)> {
    let mut keys = Vec::new();
    loop {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(root) => {
                let mut path = root.name.to_string();
                for key in keys.into_iter().rev() {
                    path.push('.');
                    path.push_str(key);
                }
                return Some((root, path));
            }
            Expression::StaticMemberExpression(member) if !member.optional => {
                keys.push(member.property.name.as_str());
                expr = &member.object;
            }
            _ => return None,
        }
    }
}

pub(crate) fn local_members<'a>(
    module: &'a str,
    export: &'a str,
    local: &'a str,
    tags: &'a [TrustedSqlTag],
) -> impl Iterator<Item = String> + 'a {
    tags.iter().filter_map(move |tag| {
        let (root, path) = tag.name.split_once('.')?;
        (root == export
            && !root.is_empty()
            && !tag.module.is_empty()
            && from_configured_module(module, &tag.module))
        .then(|| format!("{local}.{path}"))
    })
}

/// Replacing a parent also replaces every configured tag beneath it.
pub(crate) fn unchanged(mut path: &str, writes: &std::collections::HashSet<String>) -> bool {
    loop {
        if writes.contains(path) {
            return false;
        }
        let Some((parent, _)) = path.rsplit_once('.') else {
            return true;
        };
        if writes.contains(&format!("{parent}.*")) {
            return false;
        }
        path = parent;
    }
}
