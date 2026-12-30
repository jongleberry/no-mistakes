use super::{rust_sources, BTreeSet, Path, PathBuf};
use no_mistakes_rules_quality as quality_rules;

const MARKDOWN_INPUTS: &str = include_str!("../../../../.github/scripts/rust-markdown-inputs.txt");

pub(crate) fn rule_ids_from_source(root: &Path) -> BTreeSet<String> {
    let rules_dir = root.join("crates/no-mistakes/src/codebase/rules");
    let mut sources = rust_sources(&rules_dir);
    sources.extend(rust_sources(
        &root.join("crates/no-mistakes-postgres-rules/src"),
    ));
    sources.extend(rust_sources(
        &root.join("crates/no-mistakes-rules-actions/src"),
    ));
    sources.extend(rust_sources(
        &root.join("crates/no-mistakes-rules-testing/src"),
    ));
    // Keep the same rule pages under snippet execution when these families move.
    let quality = root.join("crates/no-mistakes-rules-quality/src");
    sources.extend(rust_sources(&quality).into_iter().filter(|path| {
        let relative = path.strip_prefix(&quality).unwrap().to_string_lossy();
        ["structured_", "package_", "pnpm_"]
            .iter()
            .any(|prefix| relative.starts_with(prefix))
    }));
    sources.extend([
        root.join("crates/no-mistakes/src/codebase/unique_exports.rs"),
        root.join("crates/no-mistakes/src/playwright/rules.rs"),
    ]);

    let actions = read(&root.join("crates/no-mistakes-actions-engine/src/ids.rs"));
    let testing = read(&root.join("crates/no-mistakes-testing-engine/src/ids.rs"));
    let ids = regex::Regex::new(r#"pub const [A-Z_]+: &str =\s*"([^"]+)";"#).unwrap();
    sources
        .into_iter()
        .flat_map(|path| {
            read(&path)
                .lines()
                .filter_map(|line| {
                    let line = line.trim();
                    let is_rule_constant = line.starts_with("pub const RULE_ID: &str = \"")
                        || line.starts_with("pub const REQUIRED_DOC_SECTION_RULE_ID: &str = \"")
                        || line.starts_with("pub(crate) const FORBIDDEN_CALLS_RULE_ID: &str = \"")
                        || line.starts_with(
                            "pub(crate) const TEST_NO_LIVE_REPOSITORY_SCAN_RULE_ID: &str = \"",
                        )
                        || line.starts_with("pub const PLAYWRIGHT_");
                    is_rule_constant
                        .then(|| line.split_once("= \"")?.1.split_once('"').map(|(id, _)| id))
                        .flatten()
                        .map(str::to_string)
                })
                .collect::<Vec<_>>()
        })
        .chain(ids.captures_iter(&actions).map(|row| row[1].to_owned()))
        .chain(ids.captures_iter(&testing).map(|row| row[1].to_owned()))
        // Preserve the documented-rule inventory as evaluators move out of core.
        .chain(
            [
                no_mistakes_rules_graph_policy::cross_module::COMPONENT_SPREADS,
                no_mistakes_rules_graph_policy::cross_module::NEVER_REEXPORTS,
                quality_rules::csp_allowed_origins::RULE_ID,
                quality_rules::finite_set_consistency::RULE_ID,
                quality_rules::markdown_child_links::RULE_ID,
                quality_rules::markdown_eval_tests::RULE_ID,
                quality_rules::markdown_link_display_text::RULE_ID,
                quality_rules::markdown_mermaid_validation::RULE_ID,
                quality_rules::markdown_reachability::RULE_ID,
                quality_rules::markdown_structure_budget::RULE_ID,
                quality_rules::query_reached_per_item::RULE_ID,
                quality_rules::required_companion_imports::RULE_ID,
                quality_rules::swift_max_lines_per_file::RULE_ID,
                quality_rules::swift_no_raw_print::RULE_ID,
                quality_rules::swift_no_unguarded_darwin_import::RULE_ID,
                quality_rules::swift_viewmodel_main_actor::RULE_ID,
                no_mistakes_rules_queues::queue_no_enqueue_in_transaction::RULE_ID,
                no_mistakes_rules_queues::queue_rate_limit_error_delay::RULE_ID,
            ]
            .map(str::to_owned),
        )
        .collect()
}

pub(super) fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(super) fn read(path: &Path) -> String {
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["md", "mdx", "markdown"]
                .iter()
                .any(|extension| ext.eq_ignore_ascii_case(extension))
        })
    {
        let resolved = path
            .canonicalize()
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        let root = repo_root().canonicalize().unwrap();
        if let Ok(relative) = resolved.strip_prefix(root) {
            assert!(
                MARKDOWN_INPUTS
                    .lines()
                    .any(|directory| relative.starts_with(directory)),
                "repository Markdown is outside Rust's CI input folders: {}",
                relative.display()
            );
        }
    }
    std::fs::read_to_string(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}
