use super::*;

fn symbol_importers(excluded: &[&str], max_depth: Option<usize>) -> Vec<(String, usize)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/symbol-importers/fixture");
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let tsconfig = crate::codebase::ts_resolver::resolve_tsconfig(None, &root).unwrap();
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan::imports_and_workspace(),
    )
    .unwrap();
    let index = SymbolIndex::build_from_root(&root, &tsconfig).unwrap();
    let excluded = excluded.iter().map(|file| root.join(file)).collect();
    let price = root.join("src/price.ts");
    graph
        .dependents_of_symbol_excluding_files(&price, "price", max_depth, None, &index, &excluded)
        .iter()
        .map(|entry| (entry.node.display_name(&root), entry.depth))
        .collect()
}

#[test]
fn an_excluded_barrel_carries_no_symbol() {
    let found = symbol_importers(&["src/barrel/index.ts"], None);
    let files: Vec<&str> = found.iter().map(|(file, _)| file.as_str()).collect();
    for behind in ["src/barrel/index.ts", "src/barrel/use-star.ts", "src/barrel/outer.ts"] {
        assert!(!files.contains(&behind), "{behind} is only behind the excluded barrel");
    }
    for kept in ["src/static/named.ts", "src/dynamic/then.ts", "src/barrel/namespace.ts"] {
        assert!(files.contains(&kept), "{kept} does not need the excluded barrel");
    }
}

#[test]
fn an_excluded_whole_module_importer_is_left_out() {
    let excluded = ["src/dynamic/whole.ts"];
    let found = symbol_importers(&excluded, None);
    assert!(!found.iter().any(|(file, _)| file == "src/dynamic/whole.ts"));
    assert!(!found.iter().any(|(file, _)| file == "tests/whole.test.ts"));
}

#[test]
fn importers_behind_barrels_are_at_depth_one_and_their_dependents_after() {
    let depth = |found: &[(String, usize)], file: &str| {
        found.iter().find(|(name, _)| name == file).map(|(_, depth)| *depth)
    };
    let all = symbol_importers(&[], None);
    assert_eq!(depth(&all, "src/barrel/use-chain.ts"), Some(1));
    assert_eq!(depth(&all, "tests/then.test.ts"), Some(2));
    assert_eq!(symbol_importers(&[], Some(0)), []);
    let direct = symbol_importers(&[], Some(1));
    assert_eq!(depth(&direct, "src/barrel/use-chain.ts"), Some(1));
    assert_eq!(depth(&direct, "tests/then.test.ts"), None);
}
