include!("edge_swift_collect_imports.rs");
include!("edge_swift_collect_packages.rs");
include!("edge_swift_visibility.rs");
include!("edge_swift_collect_manifests.rs");
include!("edge_swift_collect_http.rs");
include!("edge_swift_scope.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_swift_seeded/import_support.rs"]
mod edge_swift_collect_imports_tests;
