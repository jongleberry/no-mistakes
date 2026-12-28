//! Which call sites enumerate a directory tree.
use super::config::Enumerator;
use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
mod traversal;
pub(super) use traversal::{has_flat_traversal, node_callback_glob};

pub(super) use no_mistakes_rules_testing::test_no_live_repository_scan::enumerators::{
    enumerates, fs_enumerator_name, may_enumerate_export, spied_enumerator, FS_MODULES,
    GLOB_MODULES, UNRESOLVED_NAMES,
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scan {
    /// A call whose target resolves to an enumerating import.
    Resolved,
    /// A call that looks like enumeration but whose receiver is not resolved.
    Unresolved,
}

pub(super) fn scan_of(site: &ResolvedCallSite, extra: &[Enumerator]) -> Option<Scan> {
    // Bun takes the directory as the first scanSync argument. The constructor
    // holds the pattern, so use the ordinary directory provenance checks.
    if is_bun_glob_scan(site) {
        return Some(Scan::Resolved);
    }
    // Only the language's import.meta receiver has this unshadowable spelling.
    if is_import_meta_glob(site) {
        return Some(Scan::Resolved);
    }
    if site.targets().any(|candidate| match candidate.target {
        KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } => enumerates(specifier, export_path, extra),
        _ => false,
    }) {
        return Some(Scan::Resolved);
    }
    let terminal = site.source_callee.rsplit('.').next().unwrap_or_default();
    (site.has_unknown_target() && UNRESOLVED_NAMES.contains(&terminal)).then_some(Scan::Unresolved)
}

pub(super) fn is_bun_glob_scan(site: &ResolvedCallSite) -> bool {
    site.source_callee == "new Bun.Glob().scanSync"
}

pub(super) fn is_import_meta_glob(site: &ResolvedCallSite) -> bool {
    matches!(
        site.source_callee.as_str(),
        "import.meta.glob" | "import.meta.globEager"
    )
}

pub(super) fn uses_glob_cwd(site: &ResolvedCallSite) -> bool {
    !site.has_unknown_target()
        && !site.targets().is_empty()
        && site
            .targets()
            .all(|candidate| glob_target(candidate.target))
}

pub(super) fn is_glob(site: &ResolvedCallSite) -> bool {
    is_import_meta_glob(site)
        || site
            .targets()
            .any(|candidate| glob_target(candidate.target))
}

pub(super) fn uses_node_glob_syntax(site: &ResolvedCallSite) -> bool {
    !site.has_unknown_target()
        && !site.targets().is_empty()
        && site.targets().all(|candidate| {
            matches!(candidate.target, KnownCallTargetRef::ModuleExport { specifier, .. }
                if matches!(specifier, "fs" | "node:fs" | "fs/promises" | "node:fs/promises"))
                && glob_target(candidate.target)
        })
}

fn glob_target(target: KnownCallTargetRef<'_>) -> bool {
    let KnownCallTargetRef::ModuleExport {
        specifier,
        export_path,
        ..
    } = target
    else {
        return false;
    };
    let module = specifier.strip_prefix("node:").unwrap_or(specifier);
    let path = export_path.strip_prefix("default.").unwrap_or(export_path);
    (GLOB_MODULES.contains(&module) && enumerates(specifier, export_path, &[]))
        || fs_enumerator_name(module, path).is_some_and(|name| matches!(name, "glob" | "globSync"))
}

pub(super) fn uses_glob_root(site: &ResolvedCallSite) -> bool {
    site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownCallTargetRef::ModuleExport {
                specifier: "glob",
                ..
            }
        ) && glob_target(candidate.target)
    })
}
