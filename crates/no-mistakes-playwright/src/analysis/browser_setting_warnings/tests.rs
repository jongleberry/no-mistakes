use super::*;

fn warning(key: &'static str, config_line: u32, test_file: &str) -> BrowserSettingWarning {
    BrowserSettingWarning {
        key,
        config_file: "/repo/playwright.config.ts".into(),
        config_line,
        test_file: Arc::new(test_file.to_string()),
        test_line: 4,
        usage: "http://localhost:3000/cart".to_string(),
        other_specs: 0,
    }
}

#[test]
fn one_warning_stands_for_every_spec_of_a_config_line() {
    let kept = one_per_config_line(vec![
        warning("testIdAttribute", 6, "e2e/cart.spec.ts"),
        warning("baseURL", 5, "e2e/help.spec.ts"),
        // Two apps can report the same spec.
        warning("baseURL", 5, "e2e/cart.spec.ts"),
        warning("baseURL", 5, "e2e/cart.spec.ts"),
        warning("baseURL", 9, "e2e/cart.spec.ts"),
        warning("baseURL", 5, "e2e/orders.spec.ts"),
    ]);
    let kept: Vec<_> = kept
        .iter()
        .map(|warning| {
            (
                warning.key,
                warning.config_line,
                warning.test_file.as_str(),
                warning.other_specs,
            )
        })
        .collect();
    assert_eq!(
        kept,
        [
            ("baseURL", 5, "e2e/cart.spec.ts", 2),
            ("baseURL", 9, "e2e/cart.spec.ts", 0),
            ("testIdAttribute", 6, "e2e/cart.spec.ts", 0),
        ]
    );
}

#[test]
fn the_message_counts_the_other_specs() {
    let message = |other_specs| {
        BrowserSettingWarning {
            other_specs,
            ..warning("baseURL", 5, "e2e/cart.spec.ts")
        }
        .message(Path::new("/repo"))
    };
    assert!(!message(0).contains("affected"), "{}", message(0));
    assert!(message(1).contains("1 more spec is affected."));
    assert!(message(2).contains("2 more specs are affected."));
}
