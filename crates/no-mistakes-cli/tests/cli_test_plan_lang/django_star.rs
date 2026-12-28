use super::{fixture, run, Value};

#[test]
fn django_star_imports_keep_uncertainty_until_local_replacement() {
    let root = fixture("django-star-copy");
    let output = run(&[
        "server",
        "routes",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let warnings = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{warnings}");
    let routes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    for (module, expected, gap) in [
        ("urls", vec!["/extra"], true),
        ("direct", vec!["/extra"], true),
        ("alias", vec![], true),
        ("plus", vec!["/extra"], true),
        ("constructor", vec![], true),
        ("augment", vec!["/extra"], true),
        ("extend", vec!["/extra"], true),
        ("missing", vec!["/extra"], true),
        ("two", vec!["/extra"], true),
        ("prior", vec!["/extra", "/prior"], true),
        ("local", vec!["/extra", "/local"], false),
    ] {
        let file = format!("app/{module}.py");
        let mut actual = routes
            .iter()
            .filter(|row| row["file"] == file)
            .map(|row| row["route"].as_str().unwrap())
            .collect::<Vec<_>>();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{file}");
        let warned = warnings
            .lines()
            .any(|line| line.contains(&file) && line.contains("Unresolved Django URL pattern"));
        assert_eq!(warned, gap, "{file}: {warnings}");
    }
}
