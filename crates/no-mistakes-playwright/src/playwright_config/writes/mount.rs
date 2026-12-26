use super::{filter_bindings, BTreeMap, Expression, Program, Writes};

pub(crate) enum Selection<'a> {
    Profile(&'a str),
    Mount,
}

/// Imports and invalidated bindings are opaque when they supply the config.
/// Wrapper callees are separate from their config arguments.
pub fn exclude_config_writes<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> std::collections::BTreeSet<String> {
    let mut opaque: std::collections::BTreeSet<_> = filter_bindings(
        program,
        bindings,
        false,
        Some(Selection::Mount),
        None,
        |_, written| written,
    )
    .invalidated
    .into_keys()
    .collect();
    for statement in &program.body {
        if let oxc_ast::ast::Statement::ImportDeclaration(import) = statement {
            opaque.extend(
                import
                    .specifiers
                    .iter()
                    .flatten()
                    .map(|spec| spec.local().name.to_string()),
            );
        }
    }
    opaque
}

pub(super) fn filter<'a>(
    writes: &mut Writes<'_, '_>,
    selection: Option<Selection<'a>>,
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> Option<&'a str> {
    match selection {
        Some(Selection::Profile(name)) => Some(name),
        Some(Selection::Mount) => {
            let mut selected = Vec::new();
            let mut next = super::super::ast_nav::export_expression(program);
            let mut seen = std::collections::BTreeSet::new();
            while let Some(expr) = next.map(Expression::get_inner_expression) {
                selected.extend(
                    writes
                        .roots(expr)
                        .into_iter()
                        .filter(|root| !root.path.is_empty()),
                );
                next = match expr {
                    Expression::CallExpression(call) => {
                        call.arguments.first().and_then(|a| a.as_expression())
                    }
                    Expression::Identifier(id) if seen.insert(id.name.as_str()) => {
                        bindings.get(id.name.as_str()).copied()
                    }
                    _ => None,
                };
            }
            writes.pending.retain_mut(|(target, _)| {
                if selected.iter().any(|root| overlaps(root, target)) {
                    // The selected object or its mount changed. Invalidate the
                    // binding even for keys ignored by runner option filtering.
                    target.path.clear();
                    return true;
                }
                !matches!(target.path.first(), Some(Some(key)) if key != "basePath")
            });
            None
        }
        None => None,
    }
}

fn overlaps(root: &super::Target, target: &super::Target) -> bool {
    root.symbol == target.symbol
        && root
            .path
            .iter()
            .zip(&target.path)
            .all(|(a, b)| a.is_none() || b.is_none() || a == b)
        && !matches!(target.path.get(root.path.len()), Some(Some(key)) if key != "basePath")
}
