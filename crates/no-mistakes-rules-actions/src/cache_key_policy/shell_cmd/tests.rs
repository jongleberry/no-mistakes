use super::super::{output, text};
use super::{parts, redirect_targets};

#[test]
fn redirect_words_keep_suffixes_escapes_and_the_next_operator() {
    assert_eq!(
        redirect_targets("echo é >'x'>$GITHUB_OUTPUT"),
        vec!["x".to_string(), "$GITHUB_OUTPUT".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x > \"$OUT\".bak"),
        vec!["$OUT.bak".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x >/tmp/orders>$GITHUB_OUTPUT"),
        vec!["/tmp/orders".to_string(), "$GITHUB_OUTPUT".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x >/tmp/orders\\>name"),
        vec!["/tmp/orders>name".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x >/tmp/orders\\"),
        vec!["/tmp/orders".to_string()]
    );
    assert!(redirect_targets("echo x >\"$\"GITHUB_OUTPUT").is_empty());
    assert_eq!(
        redirect_targets("echo x >out\" widgets.lock\""),
        vec!["out widgets.lock".to_string()]
    );
    assert!(!text::command_hashes_lockfile(
        "sha256sum orders.lock >out\" widgets.lock\"",
        "widgets.lock"
    ));
    assert_eq!(
        redirect_targets("echo x > \"$OUT\"bak"),
        vec!["$OUT.bak".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x >\\$GITHUB_OUTPUT"),
        vec!["\\$GITHUB_OUTPUT".to_string()]
    );
    assert!(redirect_targets("echo x > '$OUT'\"\"").is_empty());
    assert!(redirect_targets("echo x > \"\"'$OUT'").is_empty());
    assert_eq!(
        redirect_targets("echo x > \"$OUT\"''"),
        vec!["$OUT".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x > ''\"$OUT\""),
        vec!["$OUT".to_string()]
    );
    let prove = |run: &str| output::proven_output_names(run, "widgets.lock");
    assert!(prove(
        "digest=$(sha256sum widgets.lock)\n\
         OUT=$GITHUB_OUTPUT\n\
         OUTbak=$GITHUB_OUTPUT\n\
         echo \"digest=$digest\" > \"$OUT\".bak\n\
         echo \"digest=$digest\" > \"$OUT\"bak\n\
         echo \"digest=$digest\" >\\$GITHUB_OUTPUT\n\
         echo \"digest=$digest\" > '$OUT'\"\"\n\
         echo \"digest=$digest\" > \"\"'$OUT'\n"
    )
    .is_empty());
    assert_eq!(
        prove(
            "digest=$(sha256sum widgets.lock)\n\
             OUTbak=$GITHUB_OUTPUT\n\
             OUT=$GITHUB_OUTPUT\n\
             echo \"digest=$digest\" > \"$OUTbak\"\n\
             echo \"digest=$digest\" >$GITHUB_OUTPUT\n\
             echo \"digest=$digest\" > \"$OUT\"''\n\
             echo \"digest=$digest\" > ''\"$OUT\"\n"
        ),
        vec!["digest".to_string()]
    );
    assert_eq!(
        prove(
            "digest=$(sha256sum widgets.lock)\n\
             echo \"digest=$digest\" >/tmp/orders>\"$GITHUB_OUTPUT\"\n\
             echo \"digest=$digest\" é >'x'>\"$GITHUB_OUTPUT\"\n"
        ),
        vec!["digest".to_string()]
    );
}

#[test]
fn incomplete_redirects_leave_the_lockfile_visible() {
    let cases = [
        ("sha256sum widgets.lock &", vec!["sha256sum widgets.lock"]),
        (
            "sha256sum widgets.lock >&",
            vec!["sha256sum widgets.lock >&"],
        ),
        (
            "sha256sum widgets.lock &>",
            vec!["sha256sum widgets.lock &>"],
        ),
        (
            "sha256sum widgets.lock 2>&",
            vec!["sha256sum widgets.lock 2>&"],
        ),
        ("sha256sum widgets.lock >", vec!["sha256sum widgets.lock >"]),
    ];
    for (command, expected_parts) in cases {
        assert_eq!(parts(command), expected_parts, "{command}");
        assert!(redirect_targets(command).is_empty(), "{command}");
        assert!(
            text::command_hashes_lockfile(command, "widgets.lock"),
            "{command}"
        );
        let run = format!("digest=$({command})\necho \"digest=${{digest}}\" >\"$GITHUB_OUTPUT\"\n");
        assert_eq!(
            output::proven_output_names(&run, "widgets.lock"),
            vec!["digest".to_string()],
            "{command}"
        );
    }
    assert!(parts("&").is_empty());
    assert_eq!(parts(">&"), [">&"]);
    assert_eq!(parts("&>"), ["&>"]);
    assert_eq!(parts("2>&"), ["2>&"]);
    assert_eq!(parts(">"), [">"]);
    for command in ["&", ">&", "&>", "2>&", ">"] {
        assert!(redirect_targets(command).is_empty(), "{command}");
    }
    assert_eq!(
        redirect_targets("echo >&1\"widgets.lock\""),
        vec!["1widgets.lock".to_string()]
    );
    assert!(redirect_targets("echo >&1\"2\"").is_empty());
    assert!(!text::command_hashes_lockfile(
        "sha256sum orders.lock >&1\"widgets.lock\"",
        "widgets.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum 2>&1 widgets.lock",
        "widgets.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum widgets.lock 2>out\" orders.lock\"",
        "widgets.lock"
    ));
    assert!(!text::command_hashes_lockfile(
        "sha256sum orders.lock 2>widgets.lock",
        "widgets.lock"
    ));
}

#[test]
fn quoted_and_copied_redirects_keep_only_expanded_file_targets() {
    assert!(redirect_targets("echo x > '$OUT'").is_empty());
    assert!(redirect_targets("echo x > '${OUT}'").is_empty());
    assert!(redirect_targets("echo x >&2").is_empty());
    assert!(redirect_targets("echo x >& 2").is_empty());
    assert!(redirect_targets("echo x >&").is_empty());
    assert_eq!(
        redirect_targets("echo x > 'orders.lock'"),
        vec!["orders.lock".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x > \"$OUT\""),
        vec!["$OUT".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x >& \"$OUT\""),
        vec!["$OUT".to_string()]
    );
    assert_eq!(
        redirect_targets("echo x >&\"$OUT\""),
        vec!["$OUT".to_string()]
    );
    assert_eq!(redirect_targets("echo x >& $OUT"), vec!["$OUT".to_string()]);
    assert_eq!(redirect_targets("echo x > '$1'"), vec!["$1".to_string()]);
}
