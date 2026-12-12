use super::same_type_identity;

fn enum_type() -> (String, String) {
    ("public".to_string(), "mood".to_string())
}

#[test]
fn identical_spellings_match_without_identity() {
    assert!(same_type_identity("text", "  TEXT ", None, Some("public")));
    assert!(!same_type_identity("text", "text[]", None, Some("public")));
}

#[test]
fn bare_catalog_spelling_matches_qualified_replay_identity() {
    let identity = enum_type();
    assert!(same_type_identity(
        "public.mood",
        "mood",
        Some(&identity),
        Some("public")
    ));
}

#[test]
fn bare_catalog_spelling_needs_the_deparse_schema() {
    let identity = ("audit".to_string(), "mood".to_string());
    assert!(!same_type_identity(
        "audit.mood",
        "mood",
        Some(&identity),
        Some("public")
    ));
    assert!(!same_type_identity(
        "audit.mood",
        "mood",
        Some(&identity),
        None
    ));
    assert!(same_type_identity(
        "audit.mood",
        "mood",
        Some(&identity),
        Some("audit")
    ));
}

#[test]
fn qualified_catalog_spelling_matches_bare_replay_identity() {
    let identity = enum_type();
    assert!(same_type_identity(
        "mood",
        "public.mood",
        Some(&identity),
        Some("public")
    ));
}

#[test]
fn array_spelling_matches_only_with_array_suffix() {
    let identity = enum_type();
    assert!(same_type_identity(
        "public.mood[]",
        "mood[]",
        Some(&identity),
        Some("public")
    ));
    assert!(!same_type_identity(
        "public.mood[]",
        "mood",
        Some(&identity),
        Some("public")
    ));
    assert!(!same_type_identity(
        "public.mood",
        "mood[]",
        Some(&identity),
        Some("public")
    ));
}

#[test]
fn wrong_schema_qualification_still_contradicts() {
    let identity = enum_type();
    assert!(!same_type_identity(
        "public.mood",
        "other.mood",
        Some(&identity),
        Some("public")
    ));
    assert!(!same_type_identity(
        "public.mood",
        "public.other",
        Some(&identity),
        Some("public")
    ));
}

#[test]
fn quoted_identity_matches_quoted_spelling() {
    let identity = ("public".to_string(), "Mood".to_string());
    assert!(same_type_identity(
        "public.\"Mood\"",
        "\"Mood\"",
        Some(&identity),
        Some("public")
    ));
}
