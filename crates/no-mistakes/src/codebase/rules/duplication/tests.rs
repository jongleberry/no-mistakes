use super::*;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};

#[test]
fn duplication_and_complexity_share_scoped_parser_tokens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/project")
        .canonicalize()
        .unwrap();
    let files = ["src/send.ts", "src/refund.ts"].map(|file| root.join(file));
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let paths = super::super::complexity::required_files(&root, &config, &files).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.to_vec(),
        Vec::new(),
        CheckFactPlan {
            imports: true,
            complexity_paths: paths,
            ..Default::default()
        },
        None,
        super::super::source_store_for_files(&files),
    );
    assert_eq!(facts.stats.files_parsed, files.len());
    for file in files {
        let facts = &facts.ts[&file];
        assert!(facts
            .complexity
            .standard
            .as_ref()
            .is_some_and(|values| !values.is_empty()));
        assert!(facts
            .complexity
            .duplication
            .as_ref()
            .is_some_and(|tokens| !tokens.is_empty()));
    }
}
