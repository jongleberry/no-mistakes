use globset::GlobBuilder;
use no_mistakes_invocation::platform::path::{
    normalize_os_path_cow, os_path_starts_with, strip_normalized_os_path_prefix, strip_os_path_prefix,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

include!("catalog_types.rs");
include!("catalog_emit.rs");
include!("catalog_entry_output.rs");
include!("catalog_api.rs");
include!("catalog_diagnostics.rs");
include!("catalog_covering.rs");
include!("catalog_projection.rs");
include!("catalog_projection_key.rs");
include!("catalog_membership.rs");
include!("catalog_declarations.rs");
include!("catalog_selection.rs");
include!("catalog_fallback.rs");
include!("catalog_applicable.rs");
include!("catalog_paths.rs");
include!("catalog_builder.rs");
include!("catalog_held.rs");
include!("catalog_loader.rs");
include!("catalog_by_folder.rs");
include!("catalog_resolution.rs");
include!("catalog_links.rs");
