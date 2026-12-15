mod app_identifier;
mod extract_playwright_selectors;
mod helpers;
mod playwright;
mod playwright2;
mod playwright_matchers;
mod regex_mod;
mod scan_attribute_values;
mod types;

#[test]
fn handles_single_quotes() {
    let attrs = vec!["data-pw".to_string(), "data-testid".to_string()];
    let lines = vec!["<x data-pw='val'/>".to_string()];
    let got = super::scan_selector_attribute_values(&attrs, &lines);
    assert_eq!(got, vec![("data-pw".to_string(), "val".to_string())]);
}
