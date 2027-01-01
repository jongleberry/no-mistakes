use crate::CheckFileFactsPostgresExt as _;
use std::collections::{BTreeMap, BTreeSet};

use no_mistakes_postgres_engine::check_analysis::locate::{Located, Locator};
use std::path::{Path, PathBuf};

pub(super) fn project(
    files: &mut no_mistakes_core::codebase::ts_source::FileIdMap<
        no_mistakes_core::codebase::check_facts::CheckFileFacts,
    >,
    resolve: impl FnMut(&str, &Path) -> Option<PathBuf>,
) {
    let bindings = super::imported_sql::locate::BindingFiles(&*files);
    let mut locator = Locator::new(&bindings, resolve);
    let mut affected = BTreeMap::<_, BTreeSet<_>>::new();
    for (path, file) in &*files {
        for (source, export, index) in &file.postgres().caller_alias.violations {
            let Some(target) = locator.target(source, path) else {
                continue;
            };
            let Located::Found(target, export) = locator.locate(&target, export) else {
                continue;
            };
            let Some(provider) = files.get(&target) else {
                continue;
            };
            if let Some(sites) = provider
                .postgres()
                .caller_alias
                .sites
                .get(&(export, *index))
            {
                affected
                    .entry(target)
                    .or_default()
                    .extend(sites.iter().copied());
            }
        }
    }
    for (path, sites) in affected {
        let Some(provider) = files
            .get_mut(&path)
            .and_then(|f| f.postgres_if_present_mut())
        else {
            continue;
        };
        for (_, facts) in &mut provider.embedded_sql {
            let facts = std::sync::Arc::make_mut(facts);
            for (call, span) in facts.calls.iter_mut().zip(&facts.call_spans) {
                if sites.contains(span)
                    && !call.identifier_members.is_empty()
                    && call.variants.iter().any(|variant| variant.type_annotation)
                {
                    call.variants.clear();
                    call.identifier_members.clear();
                    // Keep the unexpanded template for rules that inspect literal clauses.
                    call.identifier_failure =
                        Some("caller passes a tuple field written through a writable alias".into());
                }
            }
        }
    }
}
