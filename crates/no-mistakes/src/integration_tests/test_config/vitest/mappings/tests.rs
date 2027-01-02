use super::{count_capturing_groups, ends_with_unescaped_dollar, entry_mapping};
use crate::integration_tests::test_config::jest::mapper::{apply_compiled_mapper, compile_mapper};
use crate::integration_tests::test_config::vitest::options::AliasFind;

fn map_specifier(find: AliasFind, target: &str, specifier: &str) -> Vec<String> {
    let mapping = entry_mapping(&find, Some(target.to_string()), None);
    let compiled = compile_mapper(&[mapping]).unwrap();
    apply_compiled_mapper(&compiled, specifier)
}

#[test]
fn grouped_unanchored_regex_preserves_unmatched_suffix() {
    assert_eq!(
        map_specifier(
            AliasFind::Regex(r"^@\/(components)".to_string()),
            "/repo/mocks/$1",
            "@/components/Card",
        ),
        vec!["/repo/mocks/components/Card"]
    );
    assert_eq!(
        map_specifier(
            AliasFind::Regex(r"^@\/(?<dir>components|ui)".to_string()),
            "/repo/mocks/$1",
            "@/ui/Button",
        ),
        vec!["/repo/mocks/ui/Button"]
    );
}

#[test]
fn non_capturing_groups_and_lookarounds_do_not_shift_suffix_group() {
    assert_eq!(count_capturing_groups(r"^@/(?:a|b)/[()]+"), 0);
    assert_eq!(count_capturing_groups(r"^@/(?=a)(?!b)(?<=c)(?<!d)"), 0);
    assert_eq!(count_capturing_groups(r"^@/\(lit\)/(x)/(?<y>z)"), 2);
    assert_eq!(count_capturing_groups(r"^@/(?=(a))"), 1);
    assert_eq!(count_capturing_groups(r"^@/(a|(b))"), 2);
    assert_eq!(
        map_specifier(
            AliasFind::Regex(r"^@/(?:components|ui)".to_string()),
            "/repo/mocks/stub$1",
            "@/components/Card",
        ),
        vec!["/repo/mocks/stub$1/Card"]
    );
}

#[test]
fn escaped_trailing_dollar_is_treated_as_unanchored() {
    assert!(ends_with_unescaped_dollar(r"^foo$"));
    assert!(ends_with_unescaped_dollar(r"^foo\\$"));
    assert!(!ends_with_unescaped_dollar(r"^foo\$"));
    assert!(!ends_with_unescaped_dollar(r"^foo\\\$"));
    assert_eq!(
        map_specifier(
            AliasFind::Regex(r"^@/(dir)\$".to_string()),
            "/repo/mocks/$1",
            "@/dir$/Card",
        ),
        vec!["/repo/mocks/dir/Card"]
    );
}

#[test]
fn anchored_regex_leaves_replacement_exact() {
    assert_eq!(
        map_specifier(
            AliasFind::Regex(r"^@/(Card)$".to_string()),
            "/repo/mocks/$1Stub.tsx",
            "@/Card",
        ),
        vec!["/repo/mocks/CardStub.tsx"]
    );
    assert!(map_specifier(
        AliasFind::Regex(r"^@/(Card)$".to_string()),
        "/repo/mocks/$1Stub.tsx",
        "@/Card/extra",
    )
    .is_empty());
}
