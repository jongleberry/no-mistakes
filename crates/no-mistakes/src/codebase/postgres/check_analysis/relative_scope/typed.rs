use super::{CheckFileFacts, FileIdMap, Path, PathBuf};

pub(super) fn needed(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.values().any(|file| {
        file.postgres()
            .embedded_sql
            .iter()
            .any(|(_, facts)| !facts.pending_relative.typed.requests.is_empty())
    })
}

/// Resolve against immutable profile facts before relative projection consumes
/// them. Applying decisions in a second phase avoids file-order dependencies.
pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    let mut decisions = Vec::new();
    for (path, file) in &*files {
        for (index, (profile, facts)) in file.postgres().embedded_sql.iter().enumerate() {
            let typed = &facts.pending_relative.typed;
            let resolve_type = |source: &str, name: &str, from: &Path| {
                let target = resolve(source, from)?;
                let configured = matches!(source.split('/').next(), Some("." | ".."))
                    && profile.executor_type_names.iter().any(|ty| ty == name)
                    && crate::codebase::postgres::package_root_for_specifier(
                        &profile.import_specifier,
                        from,
                        workspace,
                        &resolve,
                    )
                    .is_some_and(|root| target.starts_with(root));
                Some((target, configured))
            };
            for (seq, request) in &typed.requests {
                let result = request.prove(path, &typed.module, &resolve_type, &|target| {
                    let target = files.get(target)?.postgres();
                    let (_, facts) = target
                        .embedded_sql
                        .iter()
                        .find(|(options, _)| options == profile)?;
                    Some(&facts.pending_relative.typed.module)
                });
                decisions.push((path.clone(), index, *seq, result));
            }
        }
    }
    for (path, index, seq, result) in decisions {
        let postgres = files
            .get_mut(&path)
            .unwrap()
            .postgres_if_present_mut()
            .unwrap();
        let pending = &mut postgres.embedded_sql[index].1.pending_relative;
        match result {
            Ok(()) => {
                pending.typed.proven.insert(seq);
            }
            Err(reason) => {
                if let Some(site) = pending.diagnostic_member_queries.get_mut(&seq) {
                    site.reason = Some(reason);
                }
            }
        }
    }
}
