use super::*;

thread_local! {
    static SAMPLES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn record_sample() {
    SAMPLES.with(|count| count.set(count.get() + 1));
}

pub(crate) fn sample_count() -> usize {
    SAMPLES.with(std::cell::Cell::get)
}

#[test]
fn sample_records_invocation_and_delegates_to_platform() {
    let before = sample_count();
    let sampled = sample();
    assert_eq!(sample_count(), before + 1);
    assert_eq!(
        sampled.is_some(),
        no_mistakes_invocation::platform::process_usage::sample_process_usage().is_some()
    );
}
