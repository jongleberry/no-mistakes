use super::super::{
    evaluate::Call,
    judge::CallDelayArgs,
    options::{DelaySpec, Target},
};

#[test]
fn custom_message_prefixes_missing_and_unanalyzable_diagnostics() {
    use super::{missing_finding, unanalyzable_finding};
    use std::path::Path;
    let site = Call {
        file: Path::new("/repo/src/a.ts"),
        line: 3,
        source_callee: "Worker.RateLimitError",
        invocation: no_mistakes_ts_facts::extract::InvocationKind::Construct,
        unknown: true,
        imports: &[],
        args: CallDelayArgs::default(),
    };
    let t = Target {
        module: "glide-mq".into(),
        export: "Worker.RateLimitError".into(),
        delay: DelaySpec::InstanceProperty("delayMs".into()),
    };
    let missing = missing_finding(
        Path::new("/repo"),
        Some("custom prefix"),
        Path::new("/repo/src/a.ts"),
        &site,
        &t,
        "omits delay",
    );
    assert!(missing.message.starts_with("custom prefix: "));
    let unan = unanalyzable_finding(
        Path::new("/repo"),
        Some("custom prefix"),
        Path::new("/repo/src/a.ts"),
        1,
        None,
        "file could not be parsed",
    );
    assert!(unan.message.starts_with("custom prefix: "));
    assert!(unan.import.is_none());
}
