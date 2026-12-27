use super::{ctx, project, Path, Sink, Unanalyzable};

fn findings(file: &str) -> Vec<super::RuleFinding> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/language-builtins");
    let source = std::fs::read_to_string(root.join(file)).unwrap();
    let sinks = [Sink {
        kind: "database".into(),
        module: "db".into(),
        export: "query".into(),
    }];
    project(
        file,
        Some(&source),
        file.rsplit_once('.').unwrap().1,
        &ctx(&sinks, Unanalyzable::Advise),
    )
}

fn calls(file: &str) -> Vec<(String, bool)> {
    findings(file)
        .into_iter()
        .map(|finding| (finding.import.unwrap(), finding.target.is_some()))
        .collect()
}

#[test]
fn resolves_direct_import_and_skips_clean_helpers() {
    assert_eq!(calls("py/a.py"), [("query".into(), true)]);
    assert!(calls("web/web.go").is_empty());
}

#[test]
fn preserves_unknown_shadowed_and_io_calls() {
    assert_eq!(
        calls("py/control.py"),
        [
            ("lookup".into(), true),
            ("helper".into(), true),
            ("receiver.append".into(), false),
            ("str".into(), false),
            ("tags.add".into(), false),
            ("out.append".into(), false),
            ("lookup".into(), false),
        ]
    );
    assert_eq!(
        calls("web/control.go"),
        [
            "sql.Open",
            "http.Get",
            "other.TrimSpace",
            "append",
            "output.Sprint"
        ]
        .map(|name| (name.to_owned(), false))
    );
}

#[test]
fn language_builtins_snapshot() {
    let cases = ["py/a.py", "py/control.py", "web/web.go", "web/control.go"]
        .map(|file| (file, findings(file)));
    insta::assert_snapshot!(
        "language_builtins",
        serde_json::to_string_pretty(&cases).unwrap()
    );
}

#[test]
fn configured_standard_library_effect_still_wins() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/language-builtins/web/control.go");
    let source = std::fs::read_to_string(path).unwrap();
    let sinks = [Sink {
        kind: "format".into(),
        module: "fmt".into(),
        export: "Errorf".into(),
    }];
    let found = project(
        "web/control.go",
        Some(&source),
        "go",
        &ctx(&sinks, Unanalyzable::Ignore),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].import.as_deref(), Some("output.Errorf"));
}
