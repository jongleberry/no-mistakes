use super::argv::{inspect_argv, ArgToken};
use super::options::{compile_options, Options, WrapperOption};

#[test]
fn validates_wrapper_and_option_constraints() {
    assert_eq!(super::RULE_ID, "gh-api-argument-safety");
    let empty = crate::config::v2::NoMistakesConfig::default();
    assert!(!super::demands_analysis(&empty));
    assert!(super::graph_plan(&empty).is_none());
    let valid_exec = Options {
        wrappers: vec![WrapperOption {
            module: "./src/exec.ts".to_owned(),
            export: "run".to_owned(),
            argument_position: None,
            program_position: None,
            includes_api: true,
        }],
        ..Default::default()
    };
    let compiled = compile_options(&valid_exec).unwrap();
    assert_eq!(compiled.wrappers[0].program_index, Some(0));
    assert_eq!(compiled.wrappers[0].argv_index, 1);

    let gh_only = Options {
        wrappers: vec![WrapperOption {
            module: "./src/gh.ts".to_owned(),
            export: "runGhApi".to_owned(),
            argument_position: Some(1),
            program_position: None,
            includes_api: false,
        }],
        ..Default::default()
    };
    let compiled = compile_options(&gh_only).unwrap();
    assert_eq!(compiled.wrappers[0].program_index, None);
    assert_eq!(compiled.wrappers[0].argv_index, 0);
    assert!(!compiled.wrappers[0].includes_api);

    let missing_arg_pos = Options {
        wrappers: vec![WrapperOption {
            module: "./src/exec.ts".to_owned(),
            export: "run".to_owned(),
            argument_position: None,
            program_position: Some(1),
            includes_api: true,
        }],
        ..Default::default()
    };
    assert!(compile_options(&missing_arg_pos).is_err());

    let same_pos = Options {
        wrappers: vec![WrapperOption {
            module: "./src/exec.ts".to_owned(),
            export: "run".to_owned(),
            argument_position: Some(2),
            program_position: Some(2),
            includes_api: true,
        }],
        ..Default::default()
    };
    assert!(compile_options(&same_pos).is_err());
}

#[test]
fn inspects_argv_query_missing_method_clean_and_unanalyzable_cases() {
    let s = |text: &str| ArgToken::Static(text.to_owned());
    let query = inspect_argv(&[s("api"), s("repos/a/b/issues?page=2")], true);
    assert!(query.endpoint_query && !query.missing_method && query.unanalyzable.is_none());

    let missing = inspect_argv(&[s("api"), s("repos/a/b/issues"), s("-F"), s("page=2")], true);
    assert!(!missing.endpoint_query && missing.missing_method && missing.unanalyzable.is_none());

    let clean_get = inspect_argv(
        &[s("api"), s("-X"), s("GET"), s("repos/a/b/issues"), s("-F"), s("page=2")],
        true,
    );
    assert!(!clean_get.endpoint_query && !clean_get.missing_method && clean_get.unanalyzable.is_none());

    let clean_input = inspect_argv(
        &[s("api"), s("--input"), s("body.json"), s("-X"), s("POST"), s("repos/a/b/issues")],
        true,
    );
    assert!(!clean_input.endpoint_query && !clean_input.missing_method && clean_input.unanalyzable.is_none());

    let non_api = inspect_argv(&[s("pr"), s("list")], true);
    assert!(!non_api.is_gh_api);

    let tpl_query = inspect_argv(
        &[
            s("api"),
            ArgToken::Template {
                quasis: vec!["repos/".to_owned(), "/issues?page=2".to_owned()],
            },
        ],
        true,
    );
    assert!(tpl_query.endpoint_query);

    let tpl_missing = inspect_argv(
        &[
            s("api"),
            ArgToken::Template {
                quasis: vec!["repos/".to_owned(), "/issues".to_owned()],
            },
            s("--field"),
            s("page=2"),
        ],
        true,
    );
    assert!(tpl_missing.missing_method);

    let dyn_endpoint = inspect_argv(&[s("api"), ArgToken::Dynamic], true);
    assert!(dyn_endpoint.unanalyzable.is_some());

    let dyn_method = inspect_argv(
        &[s("api"), s("repos/a/b/issues"), s("-F"), s("page=2"), s("-X"), ArgToken::Dynamic],
        true,
    );
    assert!(dyn_method.unanalyzable.is_some());

    let spread = inspect_argv(&[s("api"), ArgToken::Spread, s("repos/a/b/issues")], true);
    assert!(spread.unanalyzable.is_some());
}
