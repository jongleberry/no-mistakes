use super::*;

fn warning(key: &'static str, config_line: u32, test_file: &str) -> BrowserSettingWarning {
    BrowserSettingWarning {
        key,
        config_file: "/repo/playwright.config.ts".into(),
        config_line,
        test_file: Arc::new(test_file.to_string()),
        usage_file: None,
        usage_line: 4,
        usage: "http://localhost:3000/cart".to_string(),
        other_specs: Vec::new(),
    }
}

fn lost(warning: BrowserSettingWarning) -> BrowserSettingUse {
    BrowserSettingUse {
        warning,
        lost: true,
    }
}

#[test]
fn one_warning_stands_for_every_spec_of_a_config_line() {
    let kept = one_per_config_line(
        [
            warning("testIdAttribute", 6, "e2e/cart.spec.ts"),
            warning("baseURL", 5, "e2e/help.spec.ts"),
            // Two apps can report the same spec.
            warning("baseURL", 5, "e2e/cart.spec.ts"),
            warning("baseURL", 5, "e2e/cart.spec.ts"),
            warning("baseURL", 9, "e2e/cart.spec.ts"),
            warning("baseURL", 5, "e2e/orders.spec.ts"),
        ]
        .map(lost)
        .to_vec(),
    );
    let kept: Vec<(_, _, _, Vec<&str>)> = kept
        .iter()
        .map(|warning| {
            (
                warning.key,
                warning.config_line,
                warning.test_file.as_str(),
                warning
                    .other_specs
                    .iter()
                    .map(|spec| spec.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        kept,
        [
            (
                "baseURL",
                5,
                "e2e/cart.spec.ts",
                vec!["e2e/help.spec.ts", "e2e/orders.spec.ts"]
            ),
            ("baseURL", 9, "e2e/cart.spec.ts", vec![]),
            ("testIdAttribute", 6, "e2e/cart.spec.ts", vec![]),
        ]
    );
}

#[test]
fn the_message_names_every_other_spec_and_the_file_that_holds_the_use() {
    let alone = warning("baseURL", 5, "e2e/cart.spec.ts");
    let message = alone.message(Path::new("/repo"));
    assert!(message.contains("uses `http://localhost:3000/cart` at line 4,"));
    assert!(!message.contains("Also affected"), "{message}");

    let specs = ["e2e/help.spec.ts", "e2e/orders.spec.ts"];
    let reached = BrowserSettingWarning {
        usage_file: Some(Arc::new("e2e/pages/cart.ts".to_string())),
        other_specs: specs.map(|spec| Arc::new(spec.to_string())).to_vec(),
        ..alone
    };
    let message = reached.message(Path::new("/repo"));
    assert!(
        message.contains("in `e2e/pages/cart.ts` at line 4,"),
        "{message}"
    );
    let others = "Also affected: `e2e/help.spec.ts`, `e2e/orders.spec.ts`.";
    assert!(message.contains(others), "{message}");
}

#[test]
fn large_plans_count_additional_specs_and_coverage_keeps_the_evidence() {
    let mut setting = warning("testIdAttribute", 5, "first.spec.ts");
    setting.other_specs = (1..=4).map(|n| Arc::new(format!("{n}.spec.ts"))).collect();
    let plan = setting.plan_message();
    assert!(plan.contains("Also affected: 4 more specs"));
    assert!(plan.contains("first.spec.ts"));
    assert!(!plan.contains("4.spec.ts"));
    assert!(setting.message(Path::new("/repo")).contains("4.spec.ts"));
}

#[test]
fn a_call_that_one_app_matches_is_not_lost() {
    let pay = warning("testIdAttribute", 5, "e2e/cart.spec.ts");
    let later = BrowserSettingWarning {
        usage_line: 9,
        ..pay.clone()
    };
    let matched = BrowserSettingUse {
        warning: pay.clone(),
        lost: false,
    };
    // The real loss at line 9 must not hide behind the matched call before it.
    let kept = one_per_config_line(vec![lost(pay), lost(later.clone()), matched]);
    assert_eq!(kept, [later]);
}
