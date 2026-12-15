mod assertions;
mod extract;
mod patterns;

#[test]
fn callee_checks_handle_non_member_expressions() {
    let urls = super::extract_playwright_urls("goto('/')");
    assert!(urls.is_empty());
}
