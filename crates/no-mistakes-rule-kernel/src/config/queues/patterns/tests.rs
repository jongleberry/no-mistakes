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

#[test]
fn wait_source_prefilter_keeps_aliases_escapes_and_open_patterns() {
    let names = QueueWaitPatterns::new(vec![r"^submit\w*Sync$".into(), "^poll".into()]).unwrap();
    assert!(!names.may_match_source("import { x } from 'a'; const y = x({})"));
    assert!(names.may_match_source("import { submitSync as run } from 'b'"));
    assert!(names.may_match_source(r"pollTask()"));
    assert!(names.may_match_source(r"\u0073ubmitSync()"));
    let open = QueueWaitPatterns::new(vec!["^(read|write)".into()]).unwrap();
    assert!(open.may_match_source("write()"));
    assert!(!QueueWaitPatterns::default().may_match_source(r"\u0073ubmitSync()"));
}
