use std::time::Duration;

pub fn interval() -> Duration {
    Duration::from_secs(31_556_952_000)
}

pub fn milliseconds(elapsed: Duration) -> u32 {
    elapsed.subsec_nanos() / 1_000_000
}
