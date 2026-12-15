mod load;
mod parse;
mod parse_more;

#[test]
fn validate_directory_accessor_formats_optional_project_name() {
    super::validate_directory_accessor(None, None).expect("absent accessor should succeed");
    let path = std::path::Path::new("playwright.config.ts");
    let unnamed = super::validate_directory_accessor(Some(path), None)
        .unwrap_err()
        .to_string();
    assert!(unnamed.contains("playwright.config.ts: unsupported method or accessor for testDir"));
    let named = super::validate_directory_accessor(Some(path), Some("chromium"))
        .unwrap_err()
        .to_string();
    assert!(named.contains("(project chromium)"));
}
