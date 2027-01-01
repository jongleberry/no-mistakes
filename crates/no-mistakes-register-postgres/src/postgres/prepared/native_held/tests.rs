use super::super::CheckFactPlan;
use crate::CheckFactMapPostgresExt as _;
use std::path::PathBuf;

fn fixture(name: &str) -> (PathBuf, CheckFactPlan) {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture")
            .join(name),
    );
    let source = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let config = serde_yaml::from_str(&source).unwrap();
    let mut plan = CheckFactPlan::default();
    crate::postgres::configure_prepared_postgres_plan(&root, &config, &mut plan).unwrap();
    (root, plan)
}

#[test]
fn native_held_preserves_read_failure_after_inventory() {
    for (dir, file, label) in [
        ("native-go", "missing.go", "Go"),
        ("native-csharp", "Missing.cs", "C#"),
        ("native-swift", "Missing.swift", "Swift"),
        ("native-python", "missing.py", "Python"),
    ] {
        let (root, plan) = fixture(dir);
        let missing = root.join(file);
        let files = vec![missing.clone()];
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
        let facts =
            no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                &root,
                files,
                Vec::new(),
                plan,
                None,
                sources,
            );
        let expected = format!("Could not read {label} source");
        assert!(facts.postgres().native_held[&missing]
            .as_ref()
            .is_err_and(|error| error.contains(&expected)));
    }
}

#[test]
fn native_held_skips_unconfigured_files_without_reading() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture/native-go"),
    );
    let files = vec![root.join("orders.go")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files,
            Vec::new(),
            CheckFactPlan::default(),
            None,
            sources.clone(),
        );
    assert_eq!(sources.physical_read_count(), 0);
    assert!(facts.postgres().native_held.is_empty());
    assert_eq!(
        super::lang_for_extension("py"),
        Some(super::NativeLang::Python)
    );
    assert_eq!(super::lang_for_extension("txt"), None);
    assert!(super::collect_source(super::NativeLang::Go, "package p\nfunc f() {}\n").is_ok());
}

fn fixture_files(dir: &str, ext: &str) -> Vec<(String, String)> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture")
            .join(dir),
    );
    let mut out: Vec<_> = no_mistakes_core::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let src = std::fs::read_to_string(&p).unwrap();
            (name, src)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn collect_ir_acq_lines(
    stmts: &[super::model::StmtIr],
    out: &mut std::collections::BTreeSet<usize>,
) {
    use super::model::StmtIr;
    for stmt in stmts {
        match stmt {
            StmtIr::Acquire { line, .. } | StmtIr::Unanalyzable { line, .. } => {
                out.insert(*line);
            }
            StmtIr::ScopedAcquire { line, body, .. } => {
                out.insert(*line);
                collect_ir_acq_lines(body, out);
            }
            StmtIr::Block { body, .. } | StmtIr::Loop { body } => collect_ir_acq_lines(body, out),
            StmtIr::Defer { body } => collect_ir_acq_lines(body, out),
            StmtIr::Branch { arms, .. } => {
                for arm in arms {
                    collect_ir_acq_lines(arm, out);
                }
            }
            StmtIr::Try {
                body,
                handlers,
                else_body,
                finally_body,
                ..
            } => {
                collect_ir_acq_lines(body, out);
                for h in handlers {
                    collect_ir_acq_lines(&h.body, out);
                }
                collect_ir_acq_lines(else_body, out);
                collect_ir_acq_lines(finally_body, out);
            }
            _ => {}
        }
    }
}

fn ir_acq_lines(module: &super::model::ModuleIr) -> std::collections::BTreeSet<usize> {
    let mut lines = std::collections::BTreeSet::new();
    collect_ir_acq_lines(&module.init, &mut lines);
    for func in &module.funcs {
        collect_ir_acq_lines(&func.body, &mut lines);
    }
    lines
}

fn walk_ts_calls(
    root: tree_sitter::Node<'_>,
    src: &[u8],
    call_kind: &str,
    method_fn: impl Fn(tree_sitter::Node<'_>, &[u8]) -> Option<String>,
    methods: &[&str],
) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == call_kind {
            if let Some(m) = method_fn(node, src).filter(|m| methods.contains(&m.as_str())) {
                out.push((node.start_position().row + 1, m));
            }
        }
        let mut cur = node.walk();
        for c in node.named_children(&mut cur) {
            stack.push(c);
        }
    }
    out
}

#[test]
fn go_ast_acquisitions_are_all_accounted_for() {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .unwrap();
    let mut total = 0usize;
    for (file, src) in fixture_files("native-go", "go") {
        let Ok(module) = super::go::extract(&src) else {
            assert_eq!(file, "broken.go", "unexpected parse error in {file}");
            continue;
        };
        let tracked = ir_acq_lines(&module);
        let tree = parser.parse(&src, None).unwrap();
        let calls = walk_ts_calls(
            tree.root_node(),
            src.as_bytes(),
            "call_expression",
            |n, b| {
                let f = n.child_by_field_name("function")?;
                (f.kind() == "selector_expression")
                    .then(|| {
                        f.child_by_field_name("field")?
                            .utf8_text(b)
                            .ok()
                            .map(ToOwned::to_owned)
                    })
                    .flatten()
            },
            &["Acquire", "Conn", "Begin", "BeginTx"],
        );
        for (line, method) in calls {
            total += 1;
            let unrelated = file == "no_driver_dynamic.go";
            assert!(
                tracked.contains(&line) || unrelated,
                "Go {file}:{line} `{method}` was neither tracked nor marked unanalyzable"
            );
        }
    }
    assert!(total > 0);
}

#[test]
fn csharp_ast_acquisitions_are_all_accounted_for() {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .unwrap();
    let mut total = 0usize;
    for (file, src) in fixture_files("native-csharp", "cs") {
        let Ok(module) = super::csharp::extract(&src) else {
            assert!(
                matches!(file.as_str(), "Broken.cs" | "TopLevel.cs"),
                "unexpected extract error in {file}"
            );
            continue;
        };
        let tracked = ir_acq_lines(&module);
        let tree = parser.parse(&src, None).unwrap();
        let calls = walk_ts_calls(
            tree.root_node(),
            src.as_bytes(),
            "invocation_expression",
            |n, b| {
                let f = n.child_by_field_name("function")?;
                (f.kind() == "member_access_expression")
                    .then(|| {
                        f.child_by_field_name("name")?
                            .utf8_text(b)
                            .ok()
                            .map(ToOwned::to_owned)
                    })
                    .flatten()
            },
            &["OpenConnectionAsync", "OpenConnection"],
        );
        for (line, method) in calls {
            total += 1;
            let unrelated = file == "NoDriverDynamic.cs";
            assert!(
                tracked.contains(&line) || unrelated,
                "C# {file}:{line} `{method}` was neither tracked nor marked unanalyzable"
            );
        }
    }
    assert!(total > 0);
}

#[test]
fn swift_ast_acquisitions_are_all_accounted_for() {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .unwrap();
    let mut total = 0usize;
    for (file, src) in fixture_files("native-swift", "swift") {
        let Ok(module) = super::swift::extract(&src) else {
            assert_eq!(file, "Broken.swift", "unexpected parse error in {file}");
            continue;
        };
        let tracked = ir_acq_lines(&module);
        let tree = parser.parse(&src, None).unwrap();
        let calls = walk_ts_calls(
            tree.root_node(),
            src.as_bytes(),
            "call_expression",
            |n, b| {
                let f = n.named_child(0)?;
                if f.kind() != "navigation_expression" {
                    return None;
                }
                let suffix = f
                    .child_by_field_name("suffix")
                    .or_else(|| f.named_child(1))?;
                super::swift::find_descendant(suffix, "simple_identifier")?
                    .utf8_text(b)
                    .ok()
                    .map(ToOwned::to_owned)
            },
            &[
                "withConnection",
                "withTransaction",
                "leaseConnection",
                "requestConnection",
            ],
        );
        for (line, method) in calls {
            total += 1;
            let unrelated = file == "NoDriverDynamic.swift";
            assert!(
                tracked.contains(&line) || unrelated,
                "Swift {file}:{line} `{method}` was neither tracked nor marked unanalyzable"
            );
        }
    }
    assert!(total > 0);
}

#[test]
fn python_ast_acquisitions_are_all_accounted_for() {
    use ruff_python_ast::visitor::{walk_expr, Visitor};
    use ruff_text_size::Ranged;
    struct PyAcqVisitor<'a> {
        starts: &'a [usize],
        calls: Vec<(usize, String)>,
    }
    impl<'a> Visitor<'a> for PyAcqVisitor<'_> {
        fn visit_expr(&mut self, expr: &'a ruff_python_ast::Expr) {
            if let ruff_python_ast::Expr::Call(c) = expr {
                if let ruff_python_ast::Expr::Attribute(a) = &*c.func {
                    let m = a.attr.as_str();
                    if matches!(m, "getconn" | "acquire" | "connection") {
                        let line = self
                            .starts
                            .partition_point(|&s| s <= c.range().start().to_usize());
                        self.calls.push((line, m.to_owned()));
                    }
                }
            }
            walk_expr(self, expr);
        }
    }
    let mut total = 0usize;
    for (file, src) in fixture_files("native-python", "py") {
        let Ok(module) = super::python::extract(&src) else {
            assert_eq!(file, "broken.py", "unexpected parse error in {file}");
            continue;
        };
        let tracked = ir_acq_lines(&module);
        let parsed = ruff_python_parser::parse_module(&src).unwrap();
        let mut starts = vec![0];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        let mut vis = PyAcqVisitor {
            starts: &starts,
            calls: Vec::new(),
        };
        vis.visit_body(&parsed.syntax().body);
        for (line, method) in vis.calls {
            total += 1;
            let unrelated =
                file == "no_driver_dynamic.py" || (file == "receiver_origins.py" && line == 27); // Protocol stub `async def acquire(self)`
            assert!(
                tracked.contains(&line) || unrelated,
                "Python {file}:{line} `{method}` was neither tracked nor marked unanalyzable"
            );
        }
    }
    assert!(total > 0);
}
