use super::declared_modules::{declaration_module, owns_declaration};
use super::{CheckFileFacts, FileIdMap, Path};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::ts_resolver::declarations::DeclarationResolver;
use no_mistakes_core::codebase::ts_resolver::{ImportResolver, TsConfig, TsConfigCatalog};
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

/// What the request's declaration resolver needs. A package that ships only
/// `dist/*.d.mts` resolves through its `types` or `exports` entry, as TypeScript does.
pub(super) struct Declarations<'a> {
    pub session: &'a AnalysisSession,
    pub root: &'a Path,
    pub sources: &'a SourceStore,
    pub catalog: Option<&'a TsConfigCatalog>,
    pub tsconfig: &'a TsConfig,
    pub resolver: &'a ImportResolver<'a>,
}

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
    workspace: &no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap,
    declarations: &Declarations<'_>,
    resolve_source: impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    let declared = DeclarationResolver::new(
        declarations.session,
        declarations.root,
        declarations.resolver,
        declarations.tsconfig,
        declarations.catalog,
        declarations.sources,
        Some(workspace),
    );
    let resolve = |specifier: &str, from: &Path| {
        resolve_source(specifier, from)
            .or_else(|| declared.resolve(specifier, from))
            .or_else(|| {
                // Some emitted declarations retain relative TypeScript extensions.
                // Only substitute a sibling declaration after normal resolution failed.
                if !no_mistakes_ts_analysis::ts_resolver::is_declaration_path(from)
                    || !specifier.starts_with("./") && !specifier.starts_with("../")
                {
                    return None;
                }
                let (stem, ext) = specifier.rsplit_once('.')?;
                if !matches!(ext, "ts" | "mts" | "cts") || stem.ends_with(".d") {
                    return None;
                }
                declared.resolve(&format!("{stem}.d.{ext}"), from)
            })
            .or_else(|| workspace_types(declarations, workspace, specifier, from))
    };
    let declared_modules = RefCell::new(HashMap::new());
    let mut decisions = Vec::new();
    for (path, file) in &*files {
        for (index, (profile, facts)) in file.postgres().embedded_sql.iter().enumerate() {
            let typed = &facts.pending_relative.typed;
            let resolve_type = |source: &str, name: &str, from: &Path| {
                let target = resolve(source, from)?;
                let named = profile.executor_type_names.iter().any(|ty| ty == name);
                let relative = matches!(source.split('/').next(), Some("." | ".."));
                let configured = named
                    && relative
                    && crate::postgres::package_root_for_specifier(
                        &profile.import_specifier,
                        from,
                        workspace,
                        resolve,
                    )
                    .is_some_and(|root| target.starts_with(root));
                Some((target, configured))
            };
            if typed.requests.is_empty() {
                continue;
            }
            let entry = resolve(&profile.import_specifier, path);
            let lookup = |target: &Path| {
                Some(if let Some(file) = files.get(target) {
                    let (_, facts) = file
                        .postgres()
                        .embedded_sql
                        .iter()
                        .find(|(options, _)| options == profile)?;
                    facts.pending_relative.typed.module.as_ref().clone()
                } else {
                    declaration_module(declarations, &declared_modules, target, profile)?
                })
            };
            for (seq, request) in &typed.requests {
                let proofs = request.prove_each(path, &typed.module, &resolve_type, &|target| {
                    let mut module = lookup(target)?;
                    // Configure a clone: the importing file determines which driver is visible.
                    if entry.as_deref() == Some(target) {
                        module.configure_exports(profile);
                    } else if owns_declaration(
                        declarations,
                        workspace,
                        profile,
                        &resolve,
                        path,
                        target,
                    ) {
                        module.configure_declarations(profile);
                    } else if let Some(entry) = &entry {
                        module.configure_forwarded(profile, entry, target, &resolve, &lookup);
                    }
                    Some(module)
                });
                let error = proofs
                    .iter()
                    .find_map(|proof| proof.as_ref().err().cloned());
                let result = error.map_or(Ok(()), Err);
                let flags = proofs.iter().map(|proof| proof.is_ok()).collect();
                decisions.push((path.clone(), index, *seq, result, flags));
            }
        }
    }
    for (path, index, seq, result, flags) in decisions {
        let postgres = files
            .get_mut(&path)
            .unwrap()
            .postgres_if_present_mut()
            .unwrap();
        let pending = &mut postgres.embedded_mut(index).pending_relative;
        pending.typed.read_proofs.insert(seq, flags);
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

/// A workspace package that ships only `dist/*.d.mts` has no runtime entry to
/// resolve, so its declared `types` or `exports` entry stands in for it.
fn workspace_types(
    declarations: &Declarations<'_>,
    workspace: &no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap,
    specifier: &str,
    from: &Path,
) -> Option<PathBuf> {
    let name = crate::postgres::package_name(specifier)?;
    let package = workspace.package_by_name(name)?;
    no_mistakes_core::codebase::ts_resolver::declarations::package::resolve_in_package_dir(
        specifier,
        from,
        &package.dir,
        declarations.root,
        declarations.sources,
    )
}
