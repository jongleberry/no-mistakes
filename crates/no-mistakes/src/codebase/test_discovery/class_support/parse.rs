//! Cache compact discovery facts and return the syntax tree to the caller.
//! Spring route collection can also reuse a tree held by the source store.
use super::TestRunner;
use crate::codebase::lang_frontends::{extract_jvm_symbols, extract_php_tree_facts};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;
use tree_sitter::{Parser, Tree};

pub(super) fn should_retain_lang_facts(request: super::DiscoveryRequest<'_>) -> bool {
    request.retain_lang_facts
        && match request.runner {
            TestRunner::Php => !request.config.tests.php.apps.is_empty(),
            TestRunner::Java => !request.config.tests.java.packages.is_empty(),
            TestRunner::Kotlin => !request.config.tests.kotlin.packages.is_empty(),
            _ => false,
        }
}

pub(super) fn parse_and_cache_facts(
    path: &Path,
    source: &str,
    sources: &SourceStore,
    runner: TestRunner,
    retain_lang_facts: bool,
) -> Option<Tree> {
    let ext = path.extension()?.to_str()?;
    let language = match (runner, ext) {
        (TestRunner::Php, "php") => tree_sitter_php::LANGUAGE_PHP,
        (TestRunner::Java, "java") => tree_sitter_java::LANGUAGE,
        (TestRunner::Kotlin, "kt" | "kts") => tree_sitter_kotlin_ng::LANGUAGE,
        _ => return None,
    };
    // Spring also consumes the tree during route collection.
    let tree = if matches!(ext, "java" | "kt") && source.contains("Mapping") {
        sources.queue_tree(path, source)
    } else {
        sources.existing_queue_tree(path).or_else(|| {
            #[cfg(any(test, feature = "test-support"))]
            crate::ast::record_parse_path(path);
            let mut parser = Parser::new();
            parser.set_language(&language.into()).ok()?;
            parser.parse(source, None)
        })
    }?;
    if retain_lang_facts {
        match (runner, ext) {
            (TestRunner::Php, "php") => {
                sources.store_php_tree_facts(
                    path,
                    extract_php_tree_facts(path, tree.root_node(), source),
                );
            }
            (TestRunner::Java, "java") => {
                sources.store_jvm_discovery_symbols(
                    path,
                    extract_jvm_symbols(tree.root_node(), source, false),
                );
            }
            (TestRunner::Kotlin, "kt") => {
                sources.store_jvm_discovery_symbols(
                    path,
                    extract_jvm_symbols(tree.root_node(), source, true),
                );
            }
            _ => {}
        }
    }
    Some(tree)
}

// Only abstract classes can be support files in custom PHPUnit suites.
// PHP keywords ignore ASCII case. Leave positive matches to the parser.
pub(super) fn needs_support_tree(source: &str, custom_php: bool) -> bool {
    let keyword = b"abstract";
    let mut candidates = source.as_bytes().windows(keyword.len());
    !custom_php || candidates.any(|word| word.eq_ignore_ascii_case(keyword))
}
