// Run explicitly with nextest --run-ignored only to exercise the CI deadline.
#[test]
#[ignore]
fn stalled_reader() {
    std::thread::park_timeout(std::time::Duration::from_secs(200));
}
