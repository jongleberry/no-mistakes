use super::super::output::proven_output_names;
use super::same_name_expansion;

#[test]
fn same_name_expansions_match_only_the_whole_value() {
    let keep = [
        "$digest",
        "\"$digest\"",
        "${digest}",
        "\"${digest}\"",
        "${digest%% *}",
        "${digest%%[[:space:]]*}",
        "${digest##*}",
        "${digest%tail}",
        "${digest#*}",
        "${digest:0}",
        "${digest:0:16}",
        "\"${digest#*}\";",
    ];
    for value in keep {
        assert!(same_name_expansion(value, "digest"), "{value}");
    }
    let drop = [
        "$other",
        "$digest extra",
        "${other}",
        "${digest_extra}",
        "${digest%%}",
        "${digest#}",
        "${digest%%$other}",
        "${digest/old/new}",
        "${digest:-fallback}",
        "${digest:}",
        "${digest:0:}",
        "${digest:0:16x}",
        "${digest:x}",
        "prefix${digest}",
        "${digest%% *} extra",
        "constant",
        "",
        "'${digest:0:16}'",
        "'$digest'",
    ];
    for value in drop {
        assert!(!same_name_expansion(value, "digest"), "{value}");
    }
}

#[test]
fn a_written_digest_may_be_shortened_but_not_single_quoted() {
    let names = |script: &str| {
        let run = format!("digest=$(sha256sum widgets.lock)\n{script} >> \"$GITHUB_OUTPUT\"\n");
        proven_output_names(&run, "widgets.lock")
    };
    for script in [
        "echo \"digest=${digest%% *}\"",
        "echo digest=${digest#*:}",
        "echo digest=${digest%% *}",
        "echo digest=\"${digest:0:16}\"",
        "printf 'digest=%s\\n' \"${digest%% *}\"",
        "printf \"digest=${digest%% *}\\n\"",
        "{ echo \"digest=${digest%% *}\"; }",
    ] {
        assert_eq!(names(script), ["digest"], "{script}");
    }
    for script in [
        "echo 'digest=${digest%% *}'",
        "echo digest='${digest%% *}'",
        "echo 'digest=${digest}'",
        "echo 'digest=$(sha256sum widgets.lock)'",
        "printf 'digest=%s\\n' '$digest'",
        "printf 'digest=$digest'",
        "printf 'digest=%s'",
        "echo \"digest=$digest",
        "echo digest=$(sha256sum widgets.lock",
        "echoes digest=$digest",
        "echo",
        "echo \"digest=${other%% *}\"",
        "echo \"digest=${digest%% *} extra\"",
        "echo \"digest=${digest/a/b}\"",
        "echo \"digest=${#digest}\"",
    ] {
        assert!(names(script).is_empty(), "{script}");
    }
}
