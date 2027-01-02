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
) -> Option<Module> {
    let key = (target.to_path_buf(), profile.clone());
    if let Some(known) = cache.borrow().get(&key) {
        return known.clone();
    }
    // Returning None leaves the imported receiver type unproven for `options.unanalyzable`.
    // ast-grep-ignore: no-discarded-source-read
    let module = declarations
        .sources
        .read_source_path(target)
        .ok()
        .and_then(|source| {
            declarations
                .session
                .with_program(target, &source, |program, _| {
                    Module::from_program(program, profile, false)
                })
                .ok()
        });
    cache.borrow_mut().insert(key, module.clone());
    module
}

/// Whether `target` is a declaration file of the configured package itself, or
/// of a first-party workspace package. A configured executor type name that such
/// a file declares is that executor; a re-export barrel declares nothing.
pub(super) fn owns_declaration(
    declarations: &Declarations<'_>,
    workspace: &no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap,
    profile: &EmbeddedSqlOptions,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
    from: &Path,
    target: &Path,
) -> bool {
    // The driver can be installed below a member. Its own nearest
    // manifest bounds ownership, never the enclosing workspace directory.
    let root = resolve(&profile.import_specifier, from).and_then(|entry| {
        entry.ancestors().skip(1).find_map(|dir| {
            let manifest = dir.join("package.json");
            declarations
                .sources
                .read_source_path(&manifest)
                .is_ok()
                .then(|| dir.to_path_buf())
        })
    });
    let inside = |root: &Path| {
        target
            .strip_prefix(root)
            .is_ok_and(|inner| !(inner.components()).any(|part| part.as_os_str() == "node_modules"))
    };
    root.is_some_and(|root| inside(&root))
        || target
            .ancestors()
            .skip(1)
            .find_map(|dir| workspace.package_by_dir(dir))
            .is_some_and(|package| inside(&package.dir))
}
