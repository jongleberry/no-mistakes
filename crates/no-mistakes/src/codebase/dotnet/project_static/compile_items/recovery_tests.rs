use super::{parse_project_xml, prefix};

fn recover(xml: &str) -> String {
    let error = roxmltree::Document::parse(xml).unwrap_err();
    prefix(xml, error.pos())
}

#[test]
fn preserves_complete_items_inside_an_unclosed_item_group() {
    let xml = concat!(
        "<Project>\n",
        "  <ItemGroup>\n",
        "    <Compile Include=\"../linked/Tests.cs\" />\n",
        "    <Broken Attribute=\"one\" Attribute=\"two\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let recovered = recover(xml);
    assert!(recovered.contains("<Compile Include=\"../linked/Tests.cs\" />"));
    assert!(!recovered.contains("<Broken"));
    roxmltree::Document::parse(&recovered).unwrap();
}

#[test]
fn preserves_project_root_when_the_first_child_is_malformed() {
    let xml = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup Condition=\"one\" Condition=\"two\">\n",
        "    <IsTestProject>true</IsTestProject>\n",
        "  </PropertyGroup>\n",
        "</Project>\n",
    );
    let recovered = recover(xml);
    assert!(recovered.contains("<Project Sdk=\"Microsoft.NET.Sdk\">"));
    assert!(!recovered.contains("<PropertyGroup"));
    roxmltree::Document::parse(&recovered).unwrap();
}

#[test]
fn preserves_complete_direct_children_without_duplicating_project_close() {
    let xml = concat!(
        "<Project>\n",
        "  <ItemGroup><Compile Include=\"Local.cs\" /></ItemGroup>\n",
        "  <Broken Attribute=\"one\" Attribute=\"two\" />\n",
        "</Project>\n",
    );
    let recovered = recover(xml);
    assert_eq!(recovered.matches("</Project>").count(), 1);
    roxmltree::Document::parse(&recovered).unwrap();
}

#[test]
fn parse_project_xml_validates_root_element_and_msbuild_namespace() {
    let mut recovered = String::new();
    let (doc, err) = parse_project_xml(
        "<Project xmlns=\"http://schemas.microsoft.com/developer/msbuild/2003\" />",
        &mut recovered,
    );
    assert!(doc.is_some());
    assert!(err.is_none());

    let (doc, err) = parse_project_xml("<CatalogManifest Version=\"1\" />", &mut recovered);
    assert!(doc.is_none());
    assert_eq!(
        err.as_deref(),
        Some("root element `<CatalogManifest>` is not `<Project>`")
    );

    let (doc, err) = parse_project_xml(
        "<Project xmlns=\"https://example.invalid/not-msbuild\" />",
        &mut recovered,
    );
    assert!(doc.is_none());
    assert!(err
        .as_deref()
        .is_some_and(|msg| msg.contains("unrecognized XML namespace")));
}

#[test]
fn closes_qualified_msbuild_names_after_a_truncated_item() {
    let xml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/dotnet-recovery/qualified.csproj"
    ));
    let mut recovered = String::new();
    let (doc, error) = parse_project_xml(xml, &mut recovered);
    assert!(error.is_some());
    let doc = doc.unwrap();
    let item = doc
        .descendants()
        .find(|node| node.has_tag_name("Compile"))
        .unwrap();
    assert_eq!(item.attribute("Include"), Some("Tests.cs"));
    assert!(recovered.ends_with("</m:ItemGroup></m:Project>"));
}

#[test]
fn closes_non_ascii_property_names_at_eof() {
    let xml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/dotnet-recovery/unicode.csproj"
    ));
    assert!(recover(xml).ends_with("</Résumé></PropertyGroup></Project>"));
}
