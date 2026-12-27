use super::*;
use tests::*;

#[test]
fn expanded_steps_keep_source_locations_and_possible_exports() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/expanded-steps.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/build.yml";
    let docker = crate::docker_host_ports::check_parsed(path, source, &value, false);
    let lines = |hits: &[no_mistakes_rule_kernel::finding::RuleFinding]| {
        hits.iter().map(|hit| hit.line).collect::<Vec<_>>()
    };
    assert_eq!(lines(&docker), [16, 17]);
    let check = |policy| {
        check_parsed(
            path,
            source,
            false,
            &value,
            &compile_yaml(policy),
            Unanalyzable::Advise,
            None,
        )
    };
    let flags = check("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    assert_eq!(lines(&flags.findings), [16, 17]);
    let environment = check("commands: [{command: [docker, run], requireEnv: [TOKEN]}]");
    assert!(
        environment.findings.is_empty(),
        "{:?}",
        environment.findings
    );
    assert_eq!(lines(&environment.advisories), [16, 17]);
}

#[test]
fn matrix_commands_preserve_comments_and_projected_arguments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/matrix-projection.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/projected.yml";
    let docker = crate::docker_host_ports::check_parsed(path, source, &value, false);
    let policy = compile_yaml("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    let flags = check_parsed(
        path,
        source,
        false,
        &value,
        &policy,
        Unanalyzable::Advise,
        None,
    );
    assert!(flags.findings.is_empty(), "{:?}", flags.findings);
    assert!(docker.is_empty(), "{docker:?}");
    assert!(flags.advisories.iter().any(|hit| hit.line == 21));
    assert!(flags.advisories.iter().any(|hit| hit.line == 33));
}

#[test]
fn matrix_commands_keep_pending_heredoc_boundaries() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/matrix-heredoc.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/heredoc.yml";
    let docker = crate::docker_host_ports::check_parsed(path, source, &value, false);
    let policy = compile_yaml("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    let flags = check_parsed(
        path,
        source,
        false,
        &value,
        &policy,
        Unanalyzable::Advise,
        None,
    );
    for hits in [docker, flags.findings] {
        assert_eq!(
            hits.iter().map(|hit| hit.line).collect::<Vec<_>>(),
            [10, 14],
            "{hits:?}"
        );
        assert!(
            hits.iter()
                .all(|hit| !hit.message.contains("matrix.command")),
            "{hits:?}"
        );
    }
}

#[test]
fn matrix_commands_keep_literals_beside_unresolved_executables() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-run-command-policy/fixture/matrix-independent.yml"
    ));
    let value = serde_yaml::from_str(source).unwrap();
    let path = ".github/workflows/independent.yml";
    let (docker, unknown) =
        crate::docker_host_ports::check_parsed_with_workspace(path, source, &value, false, true);
    let policy = compile_yaml("commands: [{command: [docker, run], requireArgs: [--rm]}]");
    let flags = check_parsed(
        path,
        source,
        false,
        &value,
        &policy,
        Unanalyzable::Advise,
        None,
    );
    for hits in [docker, flags.findings] {
        assert_eq!(
            hits.iter().map(|hit| hit.line).collect::<Vec<_>>(),
            [11, 15],
            "{hits:?}"
        );
        assert!(hits.iter().all(|hit| hit.message.contains("matrix.first=")));
    }
    for hits in [unknown, flags.advisories] {
        assert_eq!(
            hits.iter().map(|hit| hit.line).collect::<Vec<_>>(),
            [12, 14],
            "{hits:?}"
        );
        assert!(hits
            .iter()
            .all(|hit| !hit.message.contains("matrix.first=")));
    }
}
