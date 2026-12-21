use super::static_friends;

#[test]
fn friends_follow_xml_rules_not_substring_search() {
    let xml = r#"<Project>
  <ItemGroup>
    <!-- <InternalsVisibleTo Include="Commented.Out" /> -->
    <InternalsVisibleTo Include = "Spaced.Tests" />
    <internalsvisibleto
      INCLUDE='Single.Quoted' />
    <InternalsVisibleTo Include="  " />
    <InternalsVisibleTo Update="Other" />
  </ItemGroup>
</Project>"#;
    let friends: Vec<_> = static_friends(xml).into_iter().collect();
    assert_eq!(friends, ["Single.Quoted", "Spaced.Tests"]);
}

#[test]
fn malformed_xml_has_no_friends() {
    assert!(static_friends("<Project><InternalsVisibleTo Include=\"A\"").is_empty());
}
