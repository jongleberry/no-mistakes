use std::time::Duration;

pub fn interval() -> Duration {
    Duration::from_hours(8_765_820)
}

pub fn milliseconds(elapsed: Duration) -> u32 {
    elapsed.subsec_millis()
}
