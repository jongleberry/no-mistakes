#[cfg(not(test))]
pub fn non_test_code() {
    let _ = std::fs::read_dir(std::env::current_dir().unwrap());
}
