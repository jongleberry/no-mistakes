pub(super) fn is_pid_key(key: &str) -> bool {
    matches!(key, "pid" | "ppid" | "processid" | "process_id") || key.ends_with("_pid")
}

pub(super) fn is_timing_key(key: &str) -> bool {
    matches!(
        key,
        "elapsed"
            | "elapsed_ms"
            | "elapsedms"
            | "duration"
            | "duration_ms"
            | "durationms"
            | "duration_ns"
            | "durationns"
            | "started_ms"
            | "startedms"
            | "time_ms"
            | "timems"
            | "millis"
            | "milliseconds"
            | "micros"
            | "microseconds"
            | "nanos"
            | "timing"
            | "timings"
    )
}
