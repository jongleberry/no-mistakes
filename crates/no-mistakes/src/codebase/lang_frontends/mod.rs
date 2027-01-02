mod cli;
mod collect_all;
mod correspondence_facts;
mod correspondence_symbols;
mod dart;
pub(crate) mod declaration_lines;
pub(crate) mod django_routes;
mod elixir;
mod facts;
mod go;
#[doc(hidden)]
pub use go::{folder_import_path as go_folder_import_path, GoModuleBoundaries};
pub(crate) mod go_interfaces;
pub(crate) mod go_packages;
mod go_testing;
mod http_clients;
pub(crate) mod http_evidence;
pub(super) mod http_routes;
mod java;
mod jvm;
#[doc(hidden)]
pub mod kafka;
mod kafka_csharp;
mod kafka_csharp_calls;
mod kafka_csharp_scopes;
mod kafka_csharp_types;
mod kafka_go_consume;
mod kafka_go_fields;
mod kafka_go_imports;
pub(crate) use kafka_go_fields::GoPackages;
mod kafka_go_record;
mod kafka_literals;
mod kafka_match;
mod kafka_named_produce;
mod kafka_ruby_keywords;
mod kafka_rust_records;
mod kafka_string_literals;
mod kafka_subscription;
mod kafka_swift;
mod kafka_swift_parse;
mod kafka_topic_text;
pub(crate) mod kafka_ts;
mod kafka_ts_bindings;
mod kafka_ts_collect;
mod kafka_ts_expr;
mod kafka_ts_factory;
mod kafka_ts_frames;
mod kafka_ts_imports;
mod kafka_ts_packages;
mod kafka_ts_topics;
mod kafka_ts_types;
mod kotlin;
pub(super) mod native_bases;
pub(crate) mod native_syntax_gaps;
#[doc(hidden)]
pub mod package_scope;
mod partition;
mod php;
#[doc(hidden)]
pub mod pytest;
mod python;
mod python_method_refs;
mod python_symbol_types;
mod python_symbols;
pub(super) use python::package_initializers;
mod ruby;
pub(crate) mod rust_members;
mod rustlang;
pub(crate) mod scoped_binding_index;
#[doc(hidden)]
pub mod source_text;
mod syntax_mask;
pub(crate) fn mask_rust_code(source: &str) -> String {
    syntax_mask::rust(source)
}
mod strip;
pub(crate) use strip::{mask_strings, strip_comments_keep_strings};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod correspondence_symbols_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod facts_tests;
#[cfg(test)]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests_collect;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_extra;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_kafka;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_kafka_boundaries;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_kafka_edge_cases;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_kafka_native;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_kafka_ts;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_kafka_ts_gaps;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_more;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests_p2;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_p3;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_php_uses;

pub use cli::kafka_ts_glob_from_v2;
pub(crate) use cli::{
    each_lang_map, lang_config_from_v2, lang_config_is_empty, matching_cluster,
    queue_globs_from_v2, QueueGlobMatchers,
};
pub(crate) use collect_all::collect_all_lang_facts;
pub(crate) use correspondence_facts::CorrespondenceFacts;
#[doc(hidden)]
pub use correspondence_symbols::phpunit_classes;
pub(crate) use dart::{collect_dart_facts, extract_http_call_facts, may_supply_main};
pub(crate) use elixir::collect_elixir_facts;
pub use facts::configured_roots;
pub(crate) use facts::{module_from_path, LangFactMap, LangFileFacts, RustMembers, SubjectSymbols};
pub(crate) use go::build::collect_go_facts;
#[doc(hidden)]
pub use go::build::{
    file_matches_build as go_file_matches_build, filename_matches as go_filename_matches_build,
    matches_header as go_header_matches_build,
};
pub(crate) use go_testing::test_function as go_test_function;
pub(crate) use http_clients::{extract_dotnet_facts_from_tree, normalize_route_pattern};
pub use http_evidence::NativeRouteFact;
pub(crate) use http_evidence::{
    call_method_matches_route, call_paths_from_facts, is_method_match_uncertain, join_route_prefix,
    methods_compatible, normalize_http_method, normalize_route_path, route_pairs_from_facts,
    static_client_path, NativeHttpCallFact,
};
pub(crate) use java::collect_java_facts;
pub(crate) use jvm::{extract_jvm_symbols, JvmSymbols};
pub(crate) use kafka::scan_file as scan_kafka_file;
pub use kafka::topic_identity;
pub(crate) use kafka_ts::{
    kafka_ts_scan_fallback as scan_kafka_ts_fallback, KafkaAbstainReason, KafkaTsFacts,
};
pub(crate) use kotlin::collect_kotlin_facts;
pub(crate) use php::{
    collect_php_facts, extract_tree_facts as extract_php_tree_facts, PhpTreeFacts,
};
pub(crate) use python::collect_python_facts;
pub(crate) use python_method_refs::{
    python_method_matches, python_method_target, PythonMethodMatches, PythonMethodResolver,
    PythonMethodTarget,
};
pub(crate) use ruby::collect_ruby_facts;
pub use rustlang::extract_rust_routes_from_file;
#[doc(hidden)]
pub use rustlang::{collect_compiled_files, collect_rust_facts};
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct LangFrontendConfig {
    pub python_packages: Vec<String>,
    pub go_build: Option<crate::config::v2::schema::GoBuild>,
    pub go_modules: Vec<String>,
    pub rust_packages: Vec<String>,
    pub rails_apps: Vec<String>,
    pub php_apps: Vec<String>,
    pub php_framework: Option<String>,
    pub java_packages: Vec<String>,
    pub kotlin_packages: Vec<String>,
    pub elixir_apps: Vec<String>,
    pub dart_packages: Vec<String>,
}

#[derive(Default)]
pub(crate) struct CollectedLangFacts {
    pub python: LangFactMap,
    pub go: LangFactMap,
    pub rust: LangFactMap,
    pub ruby: LangFactMap,
    pub php: LangFactMap,
    pub java: LangFactMap,
    pub kotlin: LangFactMap,
    pub elixir: LangFactMap,
    pub dart: LangFactMap,
    pub(super) correspondence: std::sync::OnceLock<CorrespondenceFacts>,
    pub(super) php_subjects: std::sync::OnceLock<CorrespondenceFacts>,
}
