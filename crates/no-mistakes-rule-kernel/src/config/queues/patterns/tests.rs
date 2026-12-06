use super::*;

#[test]
fn patterns_share_compiled_set_dedup_and_reject_invalid_regex() {
    let mut first = QueueWaitPatterns::new(vec!["^waitFor.*".into(), "^poll.*".into()]).unwrap();
    let copy = first.clone();
    assert!(Arc::ptr_eq(&first.compiled, &copy.compiled));
    assert!(first.matches("waitForJob"));
    assert!(!first.matches("enqueueOnly"));
    first.merge(&copy).unwrap();
    let second = QueueWaitPatterns::new(vec!["^submit.*".into()]).unwrap();
    first.merge(&second).unwrap();
    assert_eq!(first.patterns(), &["^poll.*", "^submit.*", "^waitFor.*"]);
    let error = QueueWaitPatterns::new(vec!["[unclosed".into()]).unwrap_err();
    assert!(error.contains("enqueueAndWaitPatterns"), "{error}");
}
