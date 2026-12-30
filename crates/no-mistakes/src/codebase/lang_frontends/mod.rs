mod cli;
mod correspondence_facts;
mod correspondence_symbols;
mod dart;
pub(crate) mod declaration_lines;
pub(crate) mod django_routes;
mod elixir;
mod facts;
mod go;
#[doc(hidden)]
pub use go::folder_import_path as go_folder_import_path;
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
mod kotlin;
pub(super) mod native_bases;
pub(crate) mod native_syntax_gaps;
pub(crate) mod package_scope;
mod partition;
mod php;
pub(crate) mod pytest;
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
mod tests_more;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests_p2;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_p3;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_php_uses;

use std::path::{Path, PathBuf};

pub(crate) use cli::{
    each_lang_map, lang_config_from_v2, lang_config_is_empty, matching_cluster,
    queue_globs_from_v2, QueueGlobMatchers,
};
pub(crate) use correspondence_facts::CorrespondenceFacts;
#[doc(hidden)]
pub use correspondence_symbols::phpunit_classes;
pub(crate) use dart::{collect_dart_facts, declares_top_level_main, extract_http_call_facts};
pub(crate) use elixir::collect_elixir_facts;
pub use facts::configured_roots;
pub(crate) use facts::{module_from_path, LangFactMap, LangFileFacts, RustMembers, SubjectSymbols};
pub(crate) use go::build::collect_go_facts;
pub(crate) use go_testing::test_function as go_test_function;
pub(crate) use http_clients::{extract_dotnet_facts, normalize_route_pattern};
pub use http_evidence::NativeRouteFact;
pub(crate) use http_evidence::{
    call_paths_from_facts, join_route_prefix, methods_compatible, normalize_http_method,
    normalize_route_path, route_pairs_from_facts, static_client_path, NativeHttpCallFact,
};
pub(crate) use java::collect_java_facts;
pub(crate) use kafka::scan_file as scan_kafka_file;
pub use kafka::topic_identity;
pub(crate) use kotlin::collect_kotlin_facts;
pub(crate) use php::collect_php_facts;
pub(crate) use python::collect_python_facts;
pub(crate) use python_method_refs::{
    python_method_matches, python_method_target, PythonMethodMatches, PythonMethodTarget,
};
pub(crate) use ruby::collect_ruby_facts;
pub use rustlang::extract_rust_routes_from_file;
pub(crate) use rustlang::{collect_compiled_files, collect_rust_facts};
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
    correspondence: std::sync::OnceLock<CorrespondenceFacts>,
    php_subjects: std::sync::OnceLock<CorrespondenceFacts>,
}

pub(crate) fn collect_all_lang_facts(
    root: &Path,
    all_files: &[PathBuf],
    config: &LangFrontendConfig,
    sources: &crate::codebase::ts_source::SourceStore,
) -> CollectedLangFacts {
    let parts = partition::partition_files_by_extension(all_files);
    // Each collect_*_facts already file-parallelizes. Overlapping language
    // extractors with nested rayon::join raised language_frontends::extract
    // peak memory 260.8 KB → 688.5 KB, past the extra-join ≤10% memory gate.
    CollectedLangFacts {
        python: collect_python_facts(root, &parts.py, &config.python_packages, sources),
        go: match config.go_build.as_ref() {
            Some(build) => {
                go::build::collect(root, &parts.go, &config.go_modules, sources, Some(build))
            }
            None => collect_go_facts(root, &parts.go, &config.go_modules, sources),
        },
        rust: collect_rust_facts(root, &parts.rs, &config.rust_packages, sources),
        ruby: collect_ruby_facts(root, &parts.rb, &config.rails_apps, sources),
        php: collect_php_facts(
            root,
            &parts.php_universe(),
            &config.php_apps,
            config.php_framework.as_deref(),
            sources,
        ),
        java: collect_java_facts(root, &parts.java, &config.java_packages, sources),
        kotlin: collect_kotlin_facts(root, &parts.kt, &config.kotlin_packages, sources),
        elixir: collect_elixir_facts(root, &parts.elixir, &config.elixir_apps, sources),
        dart: collect_dart_facts(root, &parts.dart, &config.dart_packages, sources),
        correspondence: std::sync::OnceLock::new(),
        php_subjects: std::sync::OnceLock::new(),
    }
}

impl CollectedLangFacts {
    pub(crate) fn php_subjects(&self) -> &CorrespondenceFacts {
        self.correspondence.get().unwrap_or_else(|| {
            self.php_subjects
                .get_or_init(|| CorrespondenceFacts::php_only(self))
        })
    }

    pub(crate) fn correspondence(
        &self,
        sources: &crate::codebase::ts_source::SourceStore,
    ) -> &CorrespondenceFacts {
        self.correspondence
            .get_or_init(|| CorrespondenceFacts::collect(self, sources))
    }
}
