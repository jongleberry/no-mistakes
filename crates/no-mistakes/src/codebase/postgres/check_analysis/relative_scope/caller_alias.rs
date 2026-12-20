use std::collections::{BTreeMap, BTreeSet};

pub(super) fn project(
    files: &mut crate::codebase::ts_source::FileIdMap<crate::codebase::check_facts::CheckFileFacts>,
    resolver: &crate::codebase::ts_resolver::ImportResolver<'_>,
) {
    let mut affected = BTreeMap::<_, BTreeSet<_>>::new();
    for (path, file) in &*files {
        for (source, export, index) in &file.postgres().caller_alias.violations {
            let Some(target) = resolver.resolve(source, path) else {
                continue;
            };
            let Some(provider) = files.get(&target) else {
                continue;
            };
            if let Some(sites) = provider
                .postgres()
                .caller_alias
                .sites
                .get(&(export.clone(), *index))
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
            for (call, span) in facts.calls.iter_mut().zip(&facts.call_spans) {
                if sites.contains(span) && !call.identifier_members.is_empty() {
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
