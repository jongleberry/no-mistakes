use super::{validate, DelaySpec, Options, TargetInput};

#[test]
fn options_validation_rejects_empty_blank_duplicate_conflicts_and_out_of_range() {
    let base = |module: &str, export: &str| TargetInput {
        module: module.into(),
        export: export.into(),
        delay_argument: None,
        delay_property: None,
        instance_delay_property: None,
    };
    assert!(validate(&Options::default())
        .err()
        .unwrap()
        .to_string()
        .starts_with(super::RULE_ID));
    assert!(validate(&Options {
        targets: vec![base(" ", "GroupRateLimitError")],
    })
    .is_err());
    assert!(validate(&Options {
        targets: vec![TargetInput {
            delay_argument: Some(32),
            ..base("glide-mq", "GroupRateLimitError")
        }],
    })
    .is_err());
    assert!(validate(&Options {
        targets: vec![TargetInput {
            delay_property: Some("  ".into()),
            ..base("glide-mq", "GroupRateLimitError")
        }],
    })
    .is_err());
    assert!(validate(&Options {
        targets: vec![TargetInput {
            instance_delay_property: Some("  ".into()),
            ..base("glide-mq", "Worker.RateLimitError")
        }],
    })
    .is_err());
    assert!(validate(&Options {
        targets: vec![TargetInput {
            delay_argument: Some(0),
            instance_delay_property: Some("delayMs".into()),
            ..base("glide-mq", "Worker.RateLimitError")
        }],
    })
    .is_err());
    assert!(validate(&Options {
        targets: vec![
            base("glide-mq", "GroupRateLimitError"),
            TargetInput {
                delay_argument: Some(1),
                ..base("glide-mq", "GroupRateLimitError")
            },
        ],
    })
    .is_err());
    let valid = validate(&Options {
        targets: vec![TargetInput {
            instance_delay_property: Some("delayMs".into()),
            ..base("glide-mq", "Worker.RateLimitError")
        }],
    })
    .unwrap();
    assert_eq!(
        valid[0].delay,
        DelaySpec::InstanceProperty("delayMs".into())
    );
}
