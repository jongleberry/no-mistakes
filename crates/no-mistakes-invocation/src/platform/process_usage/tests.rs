use super::*;

#[test]
#[cfg(unix)]
fn process_peak_rss_is_available_and_positive() {
    assert!(peak_rss_kib().is_some_and(|rss| rss > 0));
}

#[test]
#[cfg(not(unix))]
fn unsupported_platform_omits_peak_rss_and_usage() {
    assert_eq!(peak_rss_kib(), None);
    assert_eq!(sample_process_usage(), None);
}

#[test]
#[cfg(unix)]
fn failed_samples_and_platform_units_preserve_memory_semantics() {
    assert_eq!(sampled_peak_rss(|_| -1, false), None);
    assert_eq!(
        sampled_peak_rss(
            |usage| {
                usage.ru_maxrss = -1;
                0
            },
            false
        ),
        None
    );
    for (bytes, expected) in [(false, 4096), (true, 4)] {
        assert_eq!(
            sampled_peak_rss(
                |usage| {
                    usage.ru_maxrss = 4096;
                    0
                },
                bytes
            ),
            Some(expected)
        );
    }
}

#[test]
#[cfg(unix)]
fn resource_samples_convert_platform_units_and_reject_failures() {
    // SAFETY: rusage contains only integer fields and integer-only time values.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    usage.ru_utime.tv_sec = 2;
    usage.ru_utime.tv_usec = 300;
    usage.ru_stime.tv_usec = 700;
    usage.ru_maxrss = 4096;
    assert!(from_sample(-1, &usage, false).is_none());
    let linux = from_sample(0, &usage, false).unwrap();
    assert_eq!(linux.user, Duration::from_micros(2_000_300));
    assert_eq!(linux.sys, Duration::from_micros(700));
    assert_eq!(linux.peak_rss_kib, 4096);
    assert_eq!(from_sample(0, &usage, true).unwrap().peak_rss_kib, 4);
    usage.ru_maxrss = -1;
    assert!(from_sample(0, &usage, false).is_none());
    usage.ru_maxrss = 1;
    usage.ru_utime.tv_sec = -1;
    assert!(from_sample(0, &usage, false).is_none());
    usage.ru_utime.tv_sec = 0;
    usage.ru_stime.tv_usec = -1;
    assert!(from_sample(0, &usage, false).is_none());
}
