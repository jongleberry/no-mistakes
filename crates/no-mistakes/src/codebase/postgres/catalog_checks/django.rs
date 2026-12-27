//! Explain missing evidence without executing or interpreting migration operations.
use super::{applications, CatalogCheckInputs, Reports, RuleDef, SourceStore};
use crate::config::v2::postgres_root_prefix;
use ruff_python_ast::{Expr, Stmt};
use std::path::Path;

/// Replay can replace a skip warning with an actual finding. Only inspect Python
/// sources for skips that survived replay, within the configured project roots.
pub(super) fn explain_skips(input: &CatalogCheckInputs<'_>, reports: &mut Reports) {
    let paths = input.sources.inventory().paths();
    let candidates = std::cell::LazyCell::new(|| {
        paths
            .iter()
            .filter(|path| {
                path.extension().is_some_and(|ext| ext == "py")
                    && path
                        .parent()
                        .is_some_and(|parent| parent.ends_with("migrations"))
            })
            .collect::<Vec<_>>()
    });
    for (_, rule) in applications(input.config) {
        let warning = Reports::skip_warning(&rule.rule);
        if reports.warnings.contains(&warning)
            && candidates
                .iter()
                .any(|path| in_scope(input, rule, path) && is_migration(input.sources, path))
        {
            reports.warnings.remove(&warning);
            reports.warnings.insert(format!(
                "{warning}. Django migrations were found but were not used as schema evidence. Apply them to a scratch database and run no-mistakes postgres catalog."
            ));
        }
    }
}

fn in_scope(input: &CatalogCheckInputs<'_>, rule: &RuleDef, path: &Path) -> bool {
    rule.projects.is_empty()
        || rule.projects.iter().any(|name| {
            input.config.projects.get(name).is_some_and(|project| {
                postgres_root_prefix(project.root.as_deref())
                    .is_none_or(|root| path.starts_with(input.root.join(root)))
            })
        })
}

fn is_migration(sources: &SourceStore, path: &Path) -> bool {
    let Ok(source) = sources.read_source_path(path) else {
        return false;
    };
    let Ok(module) = sources.python_module(path, &source) else {
        return false;
    };
    // A directory named migrations can also belong to Alembic or a custom tool.
    module.body.iter().any(|stmt| {
        let Stmt::ImportFrom(import) = stmt else {
            return false;
        };
        import.level == 0
            && import
                .module
                .as_ref()
                .is_some_and(|name| name.as_str() == "django.db")
            && import.names.iter().any(|alias| {
                alias.name.as_str() == "migrations"
                    && defines_migration(
                        &module.body,
                        alias.asname.as_ref().unwrap_or(&alias.name).as_str(),
                    )
            })
    })
}

fn defines_migration(body: &[Stmt], module: &str) -> bool {
    body.iter().any(|stmt| {
        let Stmt::ClassDef(class) = stmt else {
            return false;
        };
        class.name.as_str() == "Migration"
            && class.bases().iter().any(|base| {
                matches!(base, Expr::Attribute(attr) if attr.attr.as_str() == "Migration"
                && matches!(attr.value.as_ref(), Expr::Name(name) if name.id.as_str() == module))
            })
    })
}
