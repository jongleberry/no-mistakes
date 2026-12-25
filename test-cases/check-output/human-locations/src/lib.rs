#[allow(dead_code)]
fn retry_delay(attempt: u32) -> u32 {
    attempt * 100
}
