fn page_calls(root: &Path, pages: &[&str]) -> BTreeMap<String, Vec<String>> {
    let mut cache = Cache {
        files: HashMap::new(),
        imports: HashMap::new(),
    };
    let mut listed = BTreeMap::new();
    for page in pages {
        let mut visited = HashSet::new();
        let mut fetches = Vec::new();
        analyze_file(
            &page_file(root, page),
            root,
            &mut visited,
            &mut fetches,
            &mut cache,
            false,
            false,
        )
        .expect("page should analyze");
        let route = page
            .trim_start_matches("app")
            .trim_end_matches("/page.tsx")
            .to_string();
        let mut calls: Vec<String> = fetches
            .iter()
            .map(|call| call_line(&call.path, &call.file, call.line, side_name(&call.side)))
            .collect();
        calls.sort();
        listed.insert(route, calls);
    }
    listed
}

#[test]
fn legacy_shared_call_sites_are_listed_once_in_either_file_order() {
    let root = fixture();
    let root = root.canonicalize().expect("fixture root");
    let pages: Vec<String> = routes()
        .iter()
        .map(|route| format!("app{route}/page.tsx"))
        .collect();
    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
    let forward = page_calls(&root, &pages);
    let mut reversed = pages.clone();
    reversed.reverse();
    let reverse = page_calls(&root, &reversed);
    assert_eq!(forward, reverse, "file order changed the call sites");
    assert_eq!(forward, expected());
}
