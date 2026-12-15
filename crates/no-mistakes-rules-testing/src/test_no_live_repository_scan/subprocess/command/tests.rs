use super::shell_tests::{argv, assert_matched, known, matched_dir, matched_text, shell_flag};
use super::{uses_shell, ArgumentValue};
#[test]
fn operators_and_quoted_executables_expose_each_simple_command() {
    assert_matched("true && widget-audit check");
    assert_matched("true&&widget-audit check");
    assert_matched("true; widget-audit check");
    assert_matched("true||widget-audit check");
    assert_matched("\"widget-audit\" check");
    assert_matched("widget-au''dit check");
    assert_matched("cd && widget-audit check");
    assert_matched("cd && && widget-audit check");
    assert_matched("cd -widgets && widget-audit check");
    assert_matched("cd widgets; widget-audit check");
    assert_matched("cd widgets || widget-audit check");
    assert_eq!(
        matched_dir("cd widgets; widget-audit check").as_deref(),
        Some("widgets")
    );
    assert_eq!(
        matched_dir("cd \"widgets\" && widget-audit check").as_deref(),
        Some("widgets")
    );
    assert_eq!(
        matched_dir("cd widgets || widget-audit check").as_deref(),
        None
    );
    assert_eq!(matched_dir("true && widget-audit check").as_deref(), None);
    assert!(matched_text("cd fixtures/$DIR && widget-audit check").is_empty());
    assert!(matched_text("cd fixtures/`item` && widget-audit check").is_empty());
    assert!(matched_text("widget-audit check `date`").is_empty());
    assert!(matched_text("ITEM=$item widget-audit check").is_empty());
    assert!(matched_text("widget-audit check \\--json").is_empty());
    assert!(matched_text("cd widgets | widget-audit check").is_empty());
    assert!(matched_text("cd widgets & widget-audit check").is_empty());
    assert_eq!(
        matched_dir("cd 'fixtures/$item' && widget-audit check").as_deref(),
        Some("fixtures/$item")
    );
}

#[test]
fn shell_mode_follows_the_launcher() {
    let string = vec![known("pnpm exec widget-audit check")];
    assert!(uses_shell("exec", &string));
    assert!(uses_shell("execSync", &string));
    assert!(!uses_shell("execFile", &string));
    assert!(!uses_shell("execFileSync", &string));
    assert!(!uses_shell("fork", &string));
    assert!(!uses_shell("spawn", &string));
    assert!(!uses_shell("spawnSync", &string));

    let flagged = vec![known("pnpm exec widget-audit check"), shell_flag(true)];
    assert!(uses_shell("spawn", &flagged));
    assert!(uses_shell("spawnSync", &flagged));
    assert!(!uses_shell(
        "spawn",
        &[known("pnpm exec widget-audit check"), shell_flag(false)]
    ));

    let mut path_shell = no_mistakes_ts_facts::fx::FxHashMap::default();
    path_shell.insert("shell".to_string(), known("/bin/sh"));
    assert!(!uses_shell(
        "spawn",
        &[
            known("pnpm exec widget-audit check"),
            ArgumentValue::Object(path_shell)
        ]
    ));

    let argv_shell = vec![
        known("pnpm"),
        argv(&["exec", "widget-audit", "check"]),
        shell_flag(true),
    ];
    assert!(!uses_shell("exec", &argv_shell));
    assert!(!uses_shell("spawn", &argv_shell));
    assert!(!uses_shell(
        "spawn",
        &[
            known("pnpm exec widget-audit check"),
            ArgumentValue::Unknown
        ]
    ));
}
