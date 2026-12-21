use super::*;

fn element(xml: &str) -> roxmltree::Document<'_> {
    roxmltree::Document::parse(xml).unwrap()
}

#[test]
fn literal_property_expands_before_the_caller_splits() {
    let document = element(r#"<Compile Include="../linked/$(OptionalSources)" />"#);
    let properties = BTreeMap::from([(
        "optionalsources".to_string(),
        "First.cs;../other/SecondTests.cs".to_string(),
    )]);
    assert_eq!(
        attribute_list(document.root_element(), "Include", &properties).as_deref(),
        Some("../linked/First.cs;../other/SecondTests.cs")
    );
}

#[test]
fn unknown_or_item_expressions_stay_unexpanded() {
    let document = element(r#"<Compile Include="../linked/$(OptionalSources)" />"#);
    assert_eq!(
        attribute_list(document.root_element(), "Include", &BTreeMap::new()).as_deref(),
        Some("../linked/$(OptionalSources)")
    );
    let items = element(r#"<Compile Include="@(Extra)" />"#);
    assert_eq!(
        attribute_list(items.root_element(), "Include", &BTreeMap::new()).as_deref(),
        Some("@(Extra)")
    );
    let metadata = element(r#"<Compile Include="%(Filename)" />"#);
    assert_eq!(
        attribute_list(metadata.root_element(), "Include", &BTreeMap::new()).as_deref(),
        Some("%(Filename)")
    );
    let open = element(r#"<Compile Include="$(OptionalSources" />"#);
    assert_eq!(
        attribute_list(open.root_element(), "Include", &BTreeMap::new()).as_deref(),
        Some("$(OptionalSources")
    );
}

#[test]
fn uncertain_or_looping_values_are_not_credited() {
    let document = element("<OptionalSources>First.cs</OptionalSources>");
    let mut properties = BTreeMap::new();
    record(&mut properties, document.root_element(), true);
    assert!(properties.is_empty());
    let expression = element("<OptionalSources>$(Other)</OptionalSources>");
    properties.insert("optionalsources".to_string(), "old".to_string());
    record(&mut properties, expression.root_element(), false);
    assert!(properties.is_empty());
    properties.insert("a".to_string(), "$(A)".to_string());
    assert_eq!(expand_known("$(A)", &properties), None);
}

#[test]
fn known_list_keeps_an_unknown_sibling_property() {
    let document =
        element(r#"<Compile Include="../linked/$(OptionalSources);$(GeneratedSources)" />"#);
    let properties = BTreeMap::from([(
        "optionalsources".to_string(),
        "First.cs;../other/SecondTests.cs".to_string(),
    )]);
    assert_eq!(
        attribute_list(document.root_element(), "Include", &properties).as_deref(),
        Some("../linked/First.cs;../other/SecondTests.cs;$(GeneratedSources)")
    );
}

#[test]
fn expands_nested_properties_inside_get_path_of_file_above() {
    let document = element(
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('$(PropsFile)', '$(MSBuildThisFileDirectory)$(StartDir)'))" />"#,
    );
    let properties = BTreeMap::from([
        ("propsfile".to_string(), "first.props".to_string()),
        ("startdir".to_string(), "..".to_string()),
    ]);
    assert_eq!(
        attribute_list(document.root_element(), "Project", &properties).as_deref(),
        Some("$([MSBuild]::GetPathOfFileAbove('first.props', '$(MSBuildThisFileDirectory)..'))")
    );
}

#[test]
fn expansion_returns_completed_eighth_substitution_and_caps_beyond_eight() {
    let properties = BTreeMap::from([
        ("p1".to_string(), "1".to_string()),
        ("p2".to_string(), "2".to_string()),
        ("p3".to_string(), "3".to_string()),
        ("p4".to_string(), "4".to_string()),
        ("p5".to_string(), "5".to_string()),
        ("p6".to_string(), "6".to_string()),
        ("p7".to_string(), "7".to_string()),
        ("p8".to_string(), "8".to_string()),
        ("p9".to_string(), "9".to_string()),
    ]);
    assert_eq!(
        expand_known(
            "$(P1)/$(P2)/$(P3)/$(P4)/$(P5)/$(P6)/$(P7)/$(P8)",
            &properties
        )
        .as_deref(),
        Some("1/2/3/4/5/6/7/8")
    );
    assert_eq!(
        expand_known(
            "$(P1)/$(P2)/$(P3)/$(P4)/$(P5)/$(P6)/$(P7)/$(P8)/$(Unknown)",
            &properties
        )
        .as_deref(),
        Some("1/2/3/4/5/6/7/8/$(Unknown)")
    );
    assert_eq!(
        expand_known(
            "$(P1)/$(P2)/$(P3)/$(P4)/$(P5)/$(P6)/$(P7)/$(P8)/$(P9)",
            &properties
        ),
        None
    );

    let chain = BTreeMap::from([
        ("a1".to_string(), "$(A2)".to_string()),
        ("a2".to_string(), "$(A3)".to_string()),
        ("a3".to_string(), "$(A4)".to_string()),
        ("a4".to_string(), "$(A5)".to_string()),
        ("a5".to_string(), "$(A6)".to_string()),
        ("a6".to_string(), "$(A7)".to_string()),
        ("a7".to_string(), "$(A8)".to_string()),
        ("a8".to_string(), "done".to_string()),
    ]);
    assert_eq!(expand_known("$(A1)", &chain).as_deref(), Some("done"));
}
