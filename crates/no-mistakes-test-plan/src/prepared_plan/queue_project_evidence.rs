use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::codebase::workspaces::WorkspaceMap;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::source_access::reread_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const GLIDE_MQ: &str = "glide-mq";

/// Evidence for enabling the automatic test-plan queue projection. Configured
/// queue projects do not need this evidence; without configuration, collecting
/// project queue facts in every repository costs more than the edges can save.
pub(super) fn automatic_glide_mq_evidence(
    config: &NoMistakesConfig,
    workspace_map: &WorkspaceMap,
    discovery_files: &[PathBuf],
    sources: &SourceStore,
) -> bool {
    if no_mistakes_core::check_tasks::queues_configured(config) {
        return false;
    }
    manifests_declare_glide_mq(workspace_map, sources)
        || sources_import_glide_mq(discovery_files, sources)
}

fn manifests_declare_glide_mq(workspace_map: &WorkspaceMap, sources: &SourceStore) -> bool {
    workspace_map.manifest_dirs.iter().any(|dir| {
        let manifest = dir.join("package.json");
        match sources.parse_json_path(&manifest) {
            Ok(value) => manifest_declares_glide_mq(&value),
            // A malformed manifest cannot prove a declaration structurally, but
            // a literal package key is enough evidence to keep recall.
            Err(_) => reread_source(sources, &manifest)
                .is_some_and(|source| source.contains("\"glide-mq\"")),
        }
    })
}

fn manifest_declares_glide_mq(value: &serde_json::Value) -> bool {
    value.get("name").and_then(|name| name.as_str()) == Some(GLIDE_MQ)
        || [
            "dependencies",
            "devDependencies",
            "peerDependencies",
            "optionalDependencies",
        ]
        .into_iter()
        .any(|field| {
            value
                .get(field)
                .and_then(|dependencies| dependencies.as_object())
                .is_some_and(|dependencies| dependencies.contains_key(GLIDE_MQ))
        })
}

fn sources_import_glide_mq(discovery_files: &[PathBuf], sources: &SourceStore) -> bool {
    discovery_files.par_iter().any(|path| {
        if !is_indexable(path) {
            return false;
        }
        reread_source(sources, path).is_some_and(|source| {
            source.contains(GLIDE_MQ) && parsed_imports_glide_mq(path, source)
        })
    })
}

fn parsed_imports_glide_mq(path: &Path, source: Arc<str>) -> bool {
    no_mistakes_core::ast::with_recovered_program_status_observed(
        path,
        source,
        || {},
        |program, _, _, _| {
            no_mistakes_ts_facts::extract::extract_imports_from_program(program)
                .iter()
                .any(|import| glide_mq_specifier(&import.specifier))
        },
    )
    // An unparsable candidate may still contain the import the analyzer could
    // not recover. Recall wins over the automatic projection's saving.
    .unwrap_or(true)
}

fn glide_mq_specifier(specifier: &str) -> bool {
    specifier == GLIDE_MQ || specifier.starts_with("glide-mq/")
}
