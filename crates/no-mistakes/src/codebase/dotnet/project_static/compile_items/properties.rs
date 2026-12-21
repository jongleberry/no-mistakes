use super::Node;
use std::collections::BTreeMap;

pub(super) fn record(
    properties: &mut BTreeMap<String, String>,
    item: Node<'_, '_>,
    uncertain: bool,
) {
    let name = item.tag_name().name().trim().to_ascii_lowercase();
    if name.is_empty() {
        return;
    }
    let text = item.text().unwrap_or("").trim();
    if uncertain || has_expression(text) {
        properties.remove(&name);
        return;
    }
    properties.insert(name, text.to_string());
}

pub(super) fn attribute_list(
    item: Node<'_, '_>,
    name: &str,
    properties: &BTreeMap<String, String>,
) -> Option<String> {
    let raw = super::attribute(item, name)?;
    Some(expand_known(raw, properties).unwrap_or_else(|| raw.to_string()))
}

pub(super) fn expand_known(value: &str, properties: &BTreeMap<String, String>) -> Option<String> {
    if value.contains("@(") || value.contains("%(") {
        return None;
    }
    let mut current = value.to_string();
    let mut cursor = 0;
    let mut substitutions = 0;
    while substitutions < 8 {
        let Some(relative) = current[cursor..].find("$(") else {
            return Some(current);
        };
        let start = cursor + relative;
        let rest = &current[start + 2..];
        let end = rest.find(')')?;
        let raw_name = &rest[..end];
        if raw_name.contains("$(") {
            cursor = start + 2;
            continue;
        }
        let name = raw_name.trim().to_ascii_lowercase();
        if name.is_empty() || name.contains('$') {
            return None;
        }
        let Some(replacement) = properties.get(&name) else {
            cursor = start + 2 + end + 1;
            continue;
        };
        let mut next = String::with_capacity(current.len() + replacement.len());
        next.push_str(&current[..start]);
        next.push_str(replacement);
        next.push_str(&rest[end + 1..]);
        current = next;
        cursor = start;
        substitutions += 1;
    }
    None
}

fn has_expression(value: &str) -> bool {
    value.contains("$(") || value.contains("@(") || value.contains("%(")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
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
            Some(
                "$([MSBuild]::GetPathOfFileAbove('first.props', '$(MSBuildThisFileDirectory)..'))"
            )
        );
    }
}
