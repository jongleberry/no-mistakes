use super::OrderingKey;

fn static_key(value: &str) -> OrderingKey {
    OrderingKey::Static(value.to_string())
}

fn template(parts: &[&str]) -> OrderingKey {
    OrderingKey::Template {
        parts: parts.iter().map(|part| (*part).to_string()).collect(),
        text: "`template`".to_string(),
    }
}

#[test]
fn static_key_outside_template_static_prefix_is_disjoint() {
    assert!(static_key("cleanup").provably_disjoint(&template(&["retention:", ""])));
}

#[test]
fn static_key_inside_template_range_is_ambiguous() {
    assert!(!static_key("cleanup").provably_disjoint(&template(&["", ""])));
    assert!(!static_key("retention:archive").provably_disjoint(&template(&["retention:", ""])));
}

#[test]
fn template_middle_parts_must_match_in_order() {
    let key = template(&["foo", "mid", "bar"]);
    assert!(!static_key("fooxmidbar").provably_disjoint(&key));
    assert!(static_key("fooxbar").provably_disjoint(&key));
}

#[test]
fn templates_with_incompatible_fixed_edges_are_disjoint() {
    assert!(template(&["cleanup:", ""]).provably_disjoint(&template(&["retention:", ""])));
    assert!(template(&["", ":cleanup"]).provably_disjoint(&template(&["", ":retention"])));
}

#[test]
fn templates_with_compatible_fixed_edges_stay_ambiguous() {
    assert!(!template(&["retention:", ""]).provably_disjoint(&template(&["retention:", ""])));
    assert!(
        !template(&["retention:", ""]).provably_disjoint(&template(&["retention:archive:", ""]))
    );
}
