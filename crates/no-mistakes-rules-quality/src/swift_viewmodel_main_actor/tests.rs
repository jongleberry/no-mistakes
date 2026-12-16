use super::{evaluate, ClassDeclaration, DEFAULT_ATTRIBUTE, DEFAULT_MESSAGE, DEFAULT_SUFFIX};

#[test]
fn flags_matching_classes_without_the_configured_attribute() {
    let facts: Vec<(&str, usize, Vec<&str>)> =
        serde_json::from_str(include_str!("fixtures/classes.json")).unwrap();
    let classes = || {
        facts
            .iter()
            .map(|(name, line, attributes)| ClassDeclaration {
                name,
                line: *line,
                attributes: attributes.clone(),
            })
    };
    let defaults = evaluate(
        "Models.swift",
        classes(),
        DEFAULT_SUFFIX,
        DEFAULT_ATTRIBUTE,
        DEFAULT_MESSAGE,
    );
    let lines: Vec<_> = defaults.iter().map(|f| f.line).collect();
    assert_eq!(lines, [2, 4]);
    assert!(defaults.iter().all(|f| f.message == DEFAULT_MESSAGE));

    let custom = evaluate(
        "Models.swift",
        classes(),
        "Presenter",
        "UIActor",
        "Use the UI actor",
    );
    assert_eq!(custom.len(), 1);
    assert_eq!(custom[0].line, 6);
    assert_eq!(custom[0].message, "Use the UI actor");
}
