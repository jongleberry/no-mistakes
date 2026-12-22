use super::{csharp_sql, swift_sql};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

fn fixtures(dir: &Path, extension: &str, paths: &mut Vec<PathBuf>) {
    for item in std::fs::read_dir(dir).unwrap() {
        let item = item.unwrap();
        let ty = item.file_type().unwrap();
        let path = item.path();
        if ty.is_dir()
            && !matches!(
                item.file_name().to_str(),
                Some("target" | "node_modules" | ".git")
            )
        {
            fixtures(&path, extension, paths);
        } else if ty.is_file() && path.extension().is_some_and(|ext| ext == extension) {
            paths.push(path);
        }
    }
}

fn executor(node: Node<'_>, source: &str, swift: bool) -> Option<bool> {
    let name = if swift {
        if node.kind() != "call_expression" {
            return None;
        }
        let callee = node.named_child(0)?;
        match callee.kind() {
            "navigation_expression" => callee.named_child(1)?.named_child(0)?,
            "simple_identifier" => callee,
            _ => return None,
        }
    } else {
        if node.kind() != "invocation_expression" {
            return None;
        }
        let callee = node.child_by_field_name("function")?;
        match callee.kind() {
            "identifier" => callee,
            "conditional_access_expression" => callee
                .named_children(&mut callee.walk())
                .last()?
                .child_by_field_name("name")?,
            _ => callee.child_by_field_name("name")?,
        }
    };
    let name = source
        .get(name.byte_range())?
        .trim_matches('`')
        .trim_start_matches('@');
    Some(if swift {
        swift_sql::is_executor(name)
    } else {
        csharp_sql::is_executor(name)
    })
}

fn inventory(swift: bool) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for dir in ["test-cases", "fixtures", "crates"] {
        fixtures(
            &root.join(dir),
            if swift { "swift" } else { "cs" },
            &mut paths,
        );
    }
    assert!(!paths.is_empty());
    paths.sort();
    let mut mismatches = Vec::new();
    let mut checked = 0;
    for path in paths {
        let bytes = std::fs::read(&path).unwrap();
        let source = String::from_utf8_lossy(&bytes);
        let result = if swift {
            swift_sql::extract_with_tree(&source)
        } else {
            csharp_sql::extract_with_tree(&source)
        };
        let (calls, tree, _) = match result {
            Ok(parsed) => parsed,
            Err(message) => {
                // Only a grammar failure can excuse a missing inventory.
                let (language, label) = if swift {
                    (tree_sitter_swift::LANGUAGE, "Swift")
                } else {
                    (tree_sitter_c_sharp::LANGUAGE, "C#")
                };
                let error = super::parse_embedded(&source, &language.into(), label, |_, _| {
                    panic!("walker rejected a valid file {path:?}")
                })
                .unwrap_err();
                assert_eq!(error, message);
                assert!(
                    message.contains("incomplete or invalid"),
                    "{path:?}: {message}"
                );
                continue;
            }
        };
        let mut expected = Vec::new();
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            if executor(node, &source, swift) == Some(true) {
                expected.push((node.start_byte() as u32, node.end_byte() as u32));
            }
            stack.extend(node.named_children(&mut node.walk()));
        }
        checked += expected.len();
        expected.sort_unstable();
        let mut actual = Vec::new();
        // An execution may yield several distinct SQL alternatives. Identical
        // alternatives at the same source position indicate a duplicate visit.
        let mut alternatives = std::collections::BTreeMap::<_, Vec<_>>::new();
        for call in &calls {
            let site = call.execution_range;
            let values = alternatives.entry(site).or_default();
            let value = (&call.sql_text, &call.sql_source_positions);
            if values.is_empty() || values.contains(&value) {
                actual.push(site);
            }
            values.push(value);
        }
        actual.sort_unstable();
        if actual != expected {
            mismatches.push((path, expected, actual));
        }
    }
    assert!(checked > 0);
    assert!(mismatches.is_empty(), "{mismatches:?}");
}

#[test]
fn csharp_executor_sites_are_complete() {
    inventory(false);
}

#[test]
fn swift_executor_sites_are_complete() {
    inventory(true);
}
