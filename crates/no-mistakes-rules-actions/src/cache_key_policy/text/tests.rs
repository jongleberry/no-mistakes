use super::{
    command_hashes_lockfile, has_fragment, hash_args, is_cache_action, mentions_path,
    norm_literal_path, path_entries, yaml_plain,
};

#[test]
fn fragments_match_whole_expression_tokens() {
    assert!(has_fragment("widgets-${{ runner.os }}", "runner.os"));
    assert!(has_fragment("widgets-${{  runner.os  }}", "runner.os"));
    assert!(!has_fragment("widgets-${{ matrix.os }}", "runner.os"));
    assert!(!has_fragment("widgets-${{ runner.os_name }}", "runner.os"));
    assert!(!has_fragment("widgets-${{ runner.os.extra }}", "runner.os"));
    assert!(!has_fragment(
        "widgets-${{ matrix.runner.os }}",
        "runner.os"
    ));
    assert!(!has_fragment(
        "widgets-runner.os-${{ runner.arch }}",
        "runner.os"
    ));
    assert!(!has_fragment("${{ 'runner.os' }}", "runner.os"));
    assert!(!has_fragment("${{ \"runner.os\" }}", "runner.os"));
    assert!(has_fragment(
        "${{ 'runner.os' }}-${{ runner.os }}",
        "runner.os"
    ));
}

#[test]
fn hash_args_require_an_expression_and_keep_each_path() {
    assert_eq!(
        hash_args("${{ hashFiles('orders.lock', 'widgets.lock') }}"),
        vec!["orders.lock".to_string(), "widgets.lock".to_string()]
    );
    assert_eq!(
        hash_args("${{ hashFiles( 'widgets.lock' ) }}"),
        vec!["widgets.lock".to_string()]
    );
    assert!(hash_args("hashFiles('widgets.lock')").is_empty());
}

#[test]
fn plain_text_and_action_names_drop_quotes_comments_and_wrappers() {
    assert!(is_cache_action("\"actions/cache@v4\""));
    assert!(is_cache_action("'actions/cache/restore/'"));
    assert!(is_cache_action("ACTIONS/CACHE/SAVE"));
    assert!(!is_cache_action("actions/checkout@v4"));
    assert!(!is_cache_action("actions/cache-extra@v4"));

    assert_eq!(yaml_plain("\"widgets\\\"lock\""), "widgets\\\"lock");
    assert_eq!(yaml_plain("\"widgets.lock\" # note"), "widgets.lock");
    assert_eq!(yaml_plain("'orders.lock'"), "orders.lock");
    assert_eq!(yaml_plain("'orders.lock' extra"), "'orders.lock' extra");
    assert_eq!(yaml_plain("widgets.lock # note"), "widgets.lock");
    assert_eq!(
        yaml_plain("widgets.lock\norders.lock"),
        "widgets.lock\norders.lock"
    );
    assert_eq!(norm_literal_path(" ./.cache/widgets/ "), ".cache/widgets");
    assert_eq!(norm_literal_path("./"), "");
    assert_eq!(
        path_entries("\n.cache/widgets\n\n.cache/orders\n"),
        vec![".cache/widgets".to_string(), ".cache/orders".to_string()]
    );
    assert_eq!(
        path_entries("build #1\n\"a\"\n"),
        vec!["build #1".to_string(), "\"a\"".to_string()]
    );
}

#[test]
fn expression_helpers_skip_broken_calls_and_commented_shell() {
    assert!(!has_fragment("${{ runner.os", "runner.os"));
    assert!(!has_fragment("${{ runner.os }}", "  "));
    assert!(has_fragment("${{ xrunner.os runner.os }}", "runner.os"));
    assert!(has_fragment("${{ runner.os-extra }}", "runner.os"));
    assert!(!has_fragment("${{ \"runner.os\\extra\" }}", "runner.os"));
    assert!(!has_fragment("${{ 'runner.os''extra' }}", "runner.os"));

    assert!(hash_args("${{ hashFiles('widgets.lock'").is_empty());
    assert!(hash_args("${{ hashFiles widgets.lock }}").is_empty());
    assert!(hash_args("${{ myhashFiles('widgets.lock') }}").is_empty());
    assert_eq!(
        hash_args("${{ hashFiles('widgets.lock', '') }}"),
        vec!["widgets.lock".to_string()]
    );
    assert_eq!(
        hash_args("${{ hashFiles + hashFiles(\"orders.lock\") }}"),
        vec!["orders.lock".to_string()]
    );
    assert_eq!(
        hash_args("${{ hashFiles('widgets.lock') + hashFiles('orders.lock') }}"),
        vec!["widgets.lock".to_string(), "orders.lock".to_string()]
    );

    assert!(!mentions_path(
        "# widgets.lock\necho orders.lock",
        "widgets.lock"
    ));
    assert!(mentions_path("cat widgets.lock # keep", "widgets.lock"));
    assert!(!mentions_path("echo widgets.lock", ""));
}

#[test]
fn checksum_and_lockfile_must_share_one_command() {
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock | awk '{print $1}'",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock && echo done",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "openssl dgst -sha256 widgets.lock",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum 'widgets.lock|notes'",
        "widgets.lock|notes"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum 'a|b' widgets.lock",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "sha256sum 'widgets.lock|notes'",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "sha256sum orders.lock | grep widgets.lock",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "cat widgets.lock | sha256sum",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "echo widgets.lock ; sha256sum orders.lock",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile("&&", "widgets.lock"));
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock &&",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "sha256sum orders.lock & cat widgets.lock",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock & echo done",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock &> /tmp/orders",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "sha256sum orders.lock &> widgets.lock",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum $((1 & 2)) widgets.lock",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum 2>&1 widgets.lock",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum >&2 widgets.lock",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock <&0",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "& sha256sum widgets.lock",
        "widgets.lock"
    ));
    assert!(!command_hashes_lockfile(
        "sha256sum 2>&1 orders.lock & cat widgets.lock",
        "widgets.lock"
    ));
}

#[test]
fn checksum_pipes_and_redirects_still_name_the_lockfile() {
    assert!(command_hashes_lockfile(
        "sha256sum widgets.lock | cut -c1-64",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "shasum -a 256 widgets.lock | awk '{print $1}'",
        "widgets.lock"
    ));
    assert!(command_hashes_lockfile(
        "sha256sum < widgets.lock | cut -c1-64",
        "widgets.lock"
    ));
}
