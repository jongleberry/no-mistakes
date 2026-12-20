#[test]
fn shell_arguments() {
    let cases: Vec<(String, Option<String>, Option<String>)> =
        serde_json::from_str(include_str!("../../../fixtures/rerun.json")).unwrap();
    for (input, posix, windows) in cases {
        for (mode, expected) in [(false, posix), (true, windows)] {
            assert_eq!(
                super::render(&input, mode).as_deref(),
                expected.as_deref(),
                "{input}"
            );
        }
    }
}
