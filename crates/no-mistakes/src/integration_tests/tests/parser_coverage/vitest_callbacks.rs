use super::*;

#[derive(serde::Deserialize)]
struct Shape {
    name: String,
    source: String,
    recovered: bool,
    /// Every field that selects tests is proven, so nothing is on record as unread.
    complete: bool,
}

#[test]
fn static_callback_shapes_are_recovered_without_guessing_opaque_values() {
    let shapes: Vec<Shape> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/integration-tests/vitest-callbacks/fixture/shapes.json"
    )))
    .unwrap();
    let root = fixture("vitest-callbacks");
    let mut wrong = Vec::new();
    for shape in shapes {
        let path = root.join(format!("{}.config.mts", shape.name));
        let (projects, unresolved) =
            crate::integration_tests::runner_config::with_unresolved_vitest_projects(|| {
                parse_vitest_fixture(&shape.source, &path, &root).unwrap()
            });
        let actual = (!projects.is_empty(), unresolved.is_empty());
        if actual != (shape.recovered, shape.complete) {
            wrong.push(format!("{}: {actual:?}", shape.name));
        }
    }
    assert!(wrong.is_empty(), "(recovered, complete): {wrong:#?}");
}
