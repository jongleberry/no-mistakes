use super::super::scanner::{find_matching_delimiter, string_arg, Scanner};
use super::super::SwiftTargetFacts;
use super::arguments::{has_path, literal_name, literal_path, source_paths};
use super::parser::{list_body, manifest_dependencies};

pub(crate) fn parse_manifest_targets(source: &str) -> Vec<SwiftTargetFacts> {
    super::parser::target_calls(source)
        .into_iter()
        .filter_map(|call| {
            let name = literal_name(call.body)?;
            let deps = list_body(call.body, "dependencies")
                .map(|(list, _)| manifest_dependencies(list))
                .unwrap_or_default();
            let (roots, guessed_root) = match call.default_source_root {
                None => (Vec::new(), false),
                Some(default_root) => {
                    let path = literal_path(call.body);
                    let guessed = path.is_none() && has_path(call.body);
                    let root = path.map(std::path::PathBuf::from).unwrap_or_else(|| {
                        no_mistakes_invocation::RepoPath::resolve_os_path(
                            std::path::Path::new(default_root),
                            &name,
                        )
                    });
                    (vec![root], guessed)
                }
            };
            Some(SwiftTargetFacts {
                name,
                is_test: call.is_test,
                dependencies: deps.names,
                local_dependencies: deps.local,
                product_packages: deps.products,
                guessed_root,
                roots,
                sources: source_paths(call.body, "sources"),
                exclude: source_paths(call.body, "exclude").unwrap_or_default(),
                root_excludes: Default::default(),
                members: Vec::new(),
            })
        })
        .collect()
}

pub(crate) fn parse_local_package_paths(source: &str) -> Vec<String> {
    parse_local_package_bindings(source).into_keys().collect()
}

pub(crate) fn parse_local_package_bindings(
    source: &str,
) -> std::collections::BTreeMap<String, String> {
    let mut paths = std::collections::BTreeMap::new();
    let mut scanner = Scanner::new(source);
    while let Some(index) = scanner.next_code_index() {
        if !source[index..].starts_with(".package(") {
            continue;
        }
        let open = index + ".package".len();
        if let Some(close) = find_matching_delimiter(source, open, '(', ')') {
            let body = &source[open + 1..close];
            if let Some(path) = string_arg(body, "path") {
                let identity = string_arg(body, "name")
                    .unwrap_or_else(|| {
                        path.trim_end_matches('/')
                            .rsplit('/')
                            .next()
                            .unwrap_or(&path)
                            .to_string()
                    })
                    .to_ascii_lowercase();
                paths.insert(path, identity);
            }
            scanner.skip_to(close + 1);
        }
    }
    paths
}
