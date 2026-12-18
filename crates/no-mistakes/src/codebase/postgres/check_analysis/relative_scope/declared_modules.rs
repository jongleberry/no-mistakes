use super::typed::Declarations;
use super::Path;
use no_mistakes_postgres_engine::embedded::receiver_types::Module;
use no_mistakes_postgres_engine::EmbeddedSqlOptions;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

pub(super) type DeclaredModules = RefCell<HashMap<(PathBuf, EmbeddedSqlOptions), Option<Module>>>;

/// A declaration file is outside the analyzed sources, so its types are read
/// once per profile through the request's parser rather than a private one.
pub(super) fn declaration_module(
    declarations: &Declarations<'_>,
    cache: &DeclaredModules,
    target: &Path,
    profile: &EmbeddedSqlOptions,
    owned: bool,
) -> Option<Module> {
    let key = (target.to_path_buf(), profile.clone());
    if let Some(known) = cache.borrow().get(&key) {
        return known.clone();
    }
    let module = declarations
        .sources
        .read_source_path(target)
        .ok()
        .and_then(|source| {
            declarations
                .session
                .with_program(target, &source, |program, _| {
                    Module::from_program(program, profile, owned)
                })
                .ok()
        });
    cache.borrow_mut().insert(key, module.clone());
    module
}

/// A configured executor type name declared in a first-party workspace package
/// is that executor, the same as one declared beside the configured module.
pub(super) fn workspace_owned(
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    source: &str,
    target: &Path,
) -> bool {
    crate::codebase::postgres::package_name(source)
        .and_then(|name| workspace.package_by_name(name))
        .is_some_and(|package| target.starts_with(&package.dir))
}

/// Whether `target` is a declaration file of the configured package itself,
/// whose own `PoolClient` is then the configured executor type.
pub(super) fn owns_declaration(
    declarations: &Declarations<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    profile: &EmbeddedSqlOptions,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
    from: &Path,
    target: &Path,
) -> bool {
    let root = crate::codebase::postgres::package_root_for_specifier(
        &profile.import_specifier,
        from,
        workspace,
        resolve,
    )
    .or_else(|| {
        let entry = resolve(&profile.import_specifier, from)?;
        entry.ancestors().skip(1).find_map(|dir| {
            let manifest = dir.join("package.json");
            declarations
                .sources
                .read_source_path(&manifest)
                .is_ok()
                .then(|| dir.to_path_buf())
        })
    });
    root.is_some_and(|root| target.starts_with(root))
}
