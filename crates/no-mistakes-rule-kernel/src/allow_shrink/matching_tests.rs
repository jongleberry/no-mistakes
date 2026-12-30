use super::applications::applications_in;
use super::base::{is_fragment, BaseFile};
use super::batch::parse_batch;
use super::{BaseMatch, HeadApplication, Matcher};

fn file(path: &str, source: &str) -> BaseFile {
    BaseFile {
        path: path.to_string(),
        source: source.to_string(),
    }
}

const RULE: &str = "r";

fn base() -> Vec<super::Application> {
    applications_in(
        &[
            file(
                ".no-mistakes.yml",
                "rules:\n  - {rule: other}\n  - {rule: r, name: root-app}\n  - {rule: r, enabled: false}\n  - {rule: r}\n",
            ),
            file(
                ".no-mistakes/rules/a.yml",
                "- {rule: r}\n- {rule: r, name: frag-app, options: {x: 1}}\n",
            ),
            file(".no-mistakes/rules/empty.yml", ""),
        ],
        RULE,
        false,
    )
    .unwrap()
}

#[test]
fn applications_keep_name_file_and_enabled_ordinal() {
    let found: Vec<_> = base()
        .into_iter()
        .map(|app| (app.name, app.file, app.ordinal))
        .collect();
    assert_eq!(
        found,
        vec![
            (Some("root-app".into()), ".no-mistakes.yml".into(), 0),
            (None, ".no-mistakes.yml".into(), 1),
            (None, ".no-mistakes/rules/a.yml".into(), 0),
            (
                Some("frag-app".into()),
                ".no-mistakes/rules/a.yml".into(),
                1
            ),
        ]
    );
}

#[test]
fn a_document_that_does_not_parse_or_has_the_wrong_shape_is_an_error() {
    for (path, source) in [
        (".no-mistakes.yml", "rules: [\n"),
        (".no-mistakes.yml", "- not a mapping\n"),
        (".no-mistakes.yml", "rules: {a: 1}\n"),
        (".no-mistakes/rules/a.yml", "rules: {a: 1}\n"),
    ] {
        assert!(
            applications_in(&[file(path, source)], RULE, false).is_err(),
            "{path}"
        );
    }
    assert!(
        applications_in(&[file(".no-mistakes.yml", "")], RULE, false)
            .unwrap()
            .is_empty()
    );
    assert!(
        applications_in(&[file(".no-mistakes.yml", "rules:\n  - 3\n")], RULE, false)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_named_application_matches_by_name_in_any_file_once() {
    let base = base();
    let mut matcher = Matcher::default();
    let head = HeadApplication {
        name: Some("frag-app"),
        file: ".no-mistakes/rules/moved.yml",
        ordinal: 9,
    };
    let BaseMatch::Found(app) = matcher.find(&base, head) else {
        panic!("matched by name");
    };
    assert_eq!(app.file, ".no-mistakes/rules/a.yml");
    let BaseMatch::New { reason } = matcher.find(&base, head) else {
        panic!("a base application matches once");
    };
    assert_eq!(reason, "no application named `frag-app` at the merge base");
}

#[test]
fn an_unnamed_application_matches_only_an_unnamed_one_at_the_same_position() {
    let base = base();
    let mut matcher = Matcher::default();
    let at = |file, ordinal| HeadApplication {
        name: None,
        file,
        ordinal,
    };
    assert!(matches!(
        matcher.find(&base, at(".no-mistakes/rules/a.yml", 0)),
        BaseMatch::Found(_)
    ));
    // Position 1 holds a named application, which an unnamed one never inherits.
    assert!(matches!(
        matcher.find(&base, at(".no-mistakes/rules/a.yml", 1)),
        BaseMatch::New { .. }
    ));
    let BaseMatch::New { reason } = matcher.find(&base, at(".no-mistakes/rules/z.yml", 0)) else {
        panic!("no unnamed application at z.yml");
    };
    assert!(reason.contains("position 1"), "{reason}");
}

#[test]
fn only_config_extensions_outside_dotfiles_are_fragments() {
    assert!(is_fragment(".no-mistakes/rules/a.yml"));
    assert!(is_fragment(".no-mistakes/rules/deep/b.jsonc"));
    assert!(!is_fragment(".no-mistakes/rules/.hidden.yml"));
    assert!(!is_fragment(".no-mistakes/rules/readme.md"));
    assert!(!is_fragment(""));
}

#[test]
fn batch_output_maps_missing_and_present_blobs() {
    let output = b"abc blob 3\nfoo\nx:y missing\nabc blob 0\n\n";
    let parsed = parse_batch(output, 3).unwrap();
    assert_eq!(parsed, vec![Some("foo".into()), None, Some(String::new())]);
    assert!(parse_batch(b"abc blob 9\nfoo\n", 1).is_err());
    assert!(parse_batch(b"abc tree 3\nfoo\n", 1).is_err());
    assert!(parse_batch(b"abc blob zz\n", 1).is_err());
    assert!(parse_batch(b"", 1).is_err());
}

#[test]
fn an_explicit_fragment_path_with_a_rules_mapping_is_read_as_a_config() {
    let found = applications_in(
        &[file(".no-mistakes/rules/a.yml", "rules:\n  - {rule: r}\n")],
        RULE,
        true,
    )
    .unwrap();
    assert_eq!(found.len(), 1);
    let wrapped = file(".no-mistakes/rules/a.yml", "rules:\n  - {rule: r}\n");
    assert!(applications_in(&[wrapped], RULE, false).is_err());
}

#[test]
fn a_name_the_base_repeats_is_ambiguous_between_every_candidate() {
    let base = applications_in(
        &[file(
            ".no-mistakes.yml",
            "rules:\n  - {rule: r, name: dup}\n  - {rule: r, name: dup}\n",
        )],
        RULE,
        false,
    )
    .unwrap();
    let head = HeadApplication {
        name: Some("dup"),
        file: ".no-mistakes.yml",
        ordinal: 0,
    };
    let BaseMatch::Ambiguous(candidates) = Matcher::default().find(&base, head) else {
        panic!("a repeated base name must not pick one application");
    };
    assert_eq!(candidates.len(), 2);
}

#[test]
fn repository_shorthand_preserves_enabled_base_applications_and_options() {
    let source = include_str!(
        "../../../../test-cases/rules/options-audit/fixture/issue-8750/repository/historical.yml"
    );
    let path = ".no-mistakes.yml";
    let id = "github-actions-job-timeouts";
    let apps = applications_in(&[file(path, source)], id, false).unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].name.as_deref(), Some("slow"));
    assert_eq!(apps[0].options.0["maxMinutes"], 20);
    assert_eq!(
        super::enabled_rule_options(source, std::path::Path::new(path), id).unwrap(),
        [apps[0].options.clone()]
    );
}
