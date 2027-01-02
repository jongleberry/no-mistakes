use crate::workspace_resolution::{
    exports_to_entry_path_for_load, package_name_and_subpath, resolve_export_subpath_for_load,
    WorkspaceLoadKind,
};
use anyhow::{Context, Result};
use dashmap::mapref::entry::Entry;
use dashmap::DashMap;
use no_mistakes_invocation::RepoPath;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

include!("ts_resolver/config_ast.rs");
include!("ts_resolver/config.rs");
include!("ts_resolver/config_extends.rs");
include!("ts_resolver/package_extends.rs");
include!("ts_resolver/resolve_entry.rs");
include!("ts_resolver/visible_identity.rs");
include!("ts_resolver/visible.rs");
include!("ts_resolver/visible_forwarding.rs");
include!("ts_resolver/prepared_visible.rs");
include!("ts_resolver/session_trait.rs");
include!("ts_resolver/resolver.rs");
include!("ts_resolver/resolver_types.rs");
include!("ts_resolver/resolver_impl.rs");
include!("ts_resolver/resolver_builders.rs");
include!("ts_resolver/resolver_cache_impl.rs");
include!("ts_resolver/resolver_extensions.rs");
include!("ts_resolver/resolver_directory_main.rs");
include!("ts_resolver/resolver_paths.rs");

/// Resolve only from inventory membership. A directory manifest can override
/// its index, so callers without prepared package facts must stop there.
pub fn relative_target_from_inventory(
    importer: &Path,
    specifier: &str,
    visible: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if !is_relative_specifier(specifier) {
        return None;
    }
    let base = normalize_path(&importer.parent()?.join(specifier));
    let mut accepts = |path: &Path, _| visible(path);
    if !is_directory_relative_specifier(specifier) {
        let file = match explicit_extension(&base) {
            Some(ext) => ImportResolver::try_explicit_extension_file(&base, ext, &mut accepts),
            None => ImportResolver::try_extensionless_file(&base, &mut accepts),
        };
        if file.is_some() {
            return file;
        }
    }
    if visible(&base.join("package.json")) {
        return None;
    }
    ImportResolver::try_directory_index(&base, &mut accepts)
}

include!("ts_resolver/module_suffixes.rs");
include!("ts_resolver/resolver_candidates.rs");
include!("ts_resolver/path.rs");
include!("ts_resolver/catalog.rs");
include!("ts_resolver/catalog_config.rs");
include!("ts_resolver/scoped.rs");
include!("ts_resolver/scoped_policy.rs");
include!("ts_resolver/scoped_selection.rs");
include!("ts_resolver/scoped_setup.rs");
include!("ts_resolver/project_resolver.rs");

#[path = "ts_resolver/module_urls.rs"]
mod module_urls;
pub use module_urls::{module_url_candidates, possible_module_url_paths};

#[path = "ts_resolver/node_builtins.rs"]
mod node_builtins;
pub use node_builtins::{alternate_node_builtin_specifier, is_bare_node_builtin};

#[doc(hidden)]
#[path = "ts_resolver/declarations/package.rs"]
pub mod declarations_package;

#[doc(hidden)]
#[path = "ts_resolver/declarations/type_config.rs"]
pub mod declarations_type_config;

#[cfg(any(test, feature = "test-instrumentation"))]
#[doc(hidden)]
pub mod catalog_membership_work;

#[doc(hidden)]
pub mod scoped_test_support;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "ts_resolver/apply_own_errors_tests.rs"]
mod apply_own_errors_tests;
#[doc(hidden)]
#[path = "ts_resolver/import_classification_support.rs"]
pub mod import_classification_test_support;

#[cfg(test)]
#[path = "ts_resolver/cache_key_tests.rs"]
mod cache_key_tests;
#[cfg(test)]
#[path = "ts_resolver/unit_tests.rs"]
mod unit_tests;

#[cfg(test)]
#[path = "ts_resolver/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ts_resolver/aliases_tests.rs"]
mod aliases_tests;

#[cfg(test)]
#[path = "ts_resolver/extends_tests.rs"]
mod extends_tests;

#[cfg(test)]
#[path = "ts_resolver/extends_dot_tests.rs"]
mod extends_dot_tests;

#[cfg(test)]
#[path = "ts_resolver/normalize_path_tests.rs"]
mod normalize_path_tests;

#[cfg(test)]
#[path = "ts_resolver/config_dir_tests.rs"]
mod config_dir_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_effective_config_tests.rs"]
mod catalog_effective_config_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_resolution_mode_tests.rs"]
mod catalog_resolution_mode_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_membership_tests.rs"]
mod catalog_membership_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_matcher_tests.rs"]
mod catalog_matcher_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_builder_tests.rs"]
mod catalog_builder_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_fallback_tests.rs"]
mod catalog_fallback_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_held_tests.rs"]
mod catalog_held_tests;

#[cfg(test)]
#[path = "ts_resolver/catalog_diagnostics_tests.rs"]
mod catalog_diagnostics_tests;

#[cfg(test)]
#[path = "ts_resolver/jsconfig_and_suffix_tests.rs"]
mod jsconfig_and_suffix_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "ts_resolver/parallel_catalog_tests.rs"]
mod parallel_catalog_tests;

#[cfg(test)]
#[path = "ts_resolver/package_extends_tests.rs"]
mod package_extends_tests;

#[cfg(test)]
#[path = "ts_resolver/directory_main_tests.rs"]
mod directory_main_tests;

#[cfg(test)]
#[path = "ts_resolver/custom_conditions_tests.rs"]
mod custom_conditions_tests;
