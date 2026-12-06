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
