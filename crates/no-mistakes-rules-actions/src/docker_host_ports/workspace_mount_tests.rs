use super::*;
use crate::docker_host_ports::check_parsed_with_workspace;
use tests::{check, WORKFLOW};

fn workspace_check(script: &str) -> (usize, usize) {
    let source =
        format!("on: push\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n");
    let value = serde_yaml::from_str(&source).unwrap();
    let (findings, unknown) = check_parsed_with_workspace(WORKFLOW, &source, &value, false, true);
    (findings.len(), unknown.len())
}

#[test]
fn workspace_mounts_report_only_without_a_static_user() {
    for script in [
        "docker run -v $PWD:/work image",
        "docker run -v $(pwd):/work image",
        "docker run -v ${{ github.workspace }}:/work image",
        "docker run -v $GITHUB_WORKSPACE:/work image",
        "docker run -v ./src:/work image",
        "docker run --mount type=bind,source=$PWD,target=/work image",
        "docker run --volume=$PWD:/work image",
        "docker run -v$PWD:/work image",
        "docker run -itv$PWD:/work image",
        "docker run -v$(pwd):/work image",
        "docker create -v .:/work image",
        "podman run -v $PWD:/work image",
        "nerdctl run -v $PWD:/work image",
    ] {
        assert_eq!(workspace_check(script), (1, 0), "{script}");
    }
    for script in [
        "docker run --user 1000:1000 -v $PWD:/work image",
        "docker run -u1000 -v $PWD:/work image",
        "docker run -v $PWD:/work:ro image",
        "docker run --mount type=bind,source=$PWD,target=/work,readonly image",
        "docker run -v cache:/work image",
        "docker run --mount type=volume,source=cache,target=/work image",
        "echo docker run -v $PWD:/work image",
    ] {
        assert_eq!(workspace_check(script), (0, 0), "{script}");
    }
}

#[test]
fn workspace_unknown_forms_are_undecidable() {
    for script in [
        "docker run --mystery 1 -v $PWD:/work image",
        "docker run -v $CHECKOUT_DIR:/work image",
        "docker run --user $UID -v $PWD:/work image",
        "docker run --mount type=binds,source=$PWD,target=/work image",
        "$DOCKER run -v $PWD:/work image",
        "docker $ACTION -v $PWD:/work image",
        "${{ matrix.engine }} run -v $PWD:/work image",
        "docker run $IMAGE",
        "eval \"$SCRIPT\"",
        "bash -c \"$SCRIPT\"",
    ] {
        assert_eq!(workspace_check(script), (0, 1), "{script}");
    }
    assert_eq!(
        workspace_check("docker run --user $UID -v cache:/work image"),
        (0, 0)
    );
    assert_eq!(
        workspace_check("bash -c 'docker run -v $PWD:/work image'"),
        (1, 0)
    );
    assert_eq!(
        workspace_check("echo x; docker run -v $PWD:/work image"),
        (1, 0)
    );
}

#[test]
fn omitted_workspace_option_is_exactly_the_old_check() {
    let source =
        "on: push\njobs:\n  build:\n    steps:\n      - run: docker run -v $PWD:/work image\n";
    assert!(check(WORKFLOW, source).is_empty());
}

#[test]
fn workspace_root_users_dynamic_ordering_parent_paths_and_substitutions() {
    for script in [
        "docker run --user root -v $PWD:/work image",
        "docker run --user 0:0 -v $PWD:/work image",
    ] {
        assert_eq!(workspace_check(script), (1, 0), "{script}");
    }
    assert_eq!(
        workspace_check("docker run --user $USER --user 1000 -v $PWD:/work image"),
        (0, 0)
    );
    assert_eq!(
        workspace_check("docker run --user 1000 --user $USER -v $PWD:/work image"),
        (0, 1)
    );
    assert_eq!(
        workspace_check("OUT=$(docker run -v $PWD:/work image)"),
        (1, 0)
    );
    assert_eq!(workspace_check("docker run -v ../src:/work image"), (0, 1));
    assert_eq!(
        workspace_check("docker run -v $PWD/../src:/work image"),
        (0, 1)
    );
    assert_eq!(
        workspace_check("docker run -v $PWD/sub/../src:/work image"),
        (1, 0)
    );
    assert_eq!(
        workspace_check("docker run -v ${{ github.workspace }}/../src:/work image"),
        (0, 1)
    );
    assert_eq!(
        workspace_check("docker run -v /tmp/cache:/work image"),
        (0, 1)
    );
    assert_eq!(workspace_check("docker run -v ~/cache:/work image"), (0, 1));
    assert_eq!(workspace_check("docker run -v /cache image"), (0, 0));
}

#[test]
fn workspace_current_directory_mounts_after_cd_are_unknown_unless_fixed() {
    for script in [
        "cd /tmp; docker run -v $PWD:/work image",
        "cd /tmp; docker run -v ./src:/work image",
        "cd /tmp; docker run -v $(pwd):/work image",
    ] {
        assert_eq!(workspace_check(script), (0, 1), "{script}");
    }
    assert_eq!(
        workspace_check("cd /tmp; docker run -v $GITHUB_WORKSPACE:/work image"),
        (1, 0)
    );
    assert_eq!(
        workspace_check("docker run -v $PWD:/work image; cd /tmp"),
        (1, 0)
    );
}

#[test]
fn workspace_unknown_inline_option_does_not_hide_later_flags() {
    let (findings, unknown) = workspace_check("docker run --mystery=1 -v $PWD:/work image");
    assert_eq!((findings, unknown), (1, 0));
}

#[test]
fn workspace_definite_mounts_survive_unrelated_dynamic_arguments() {
    assert_eq!(workspace_check("docker run -v $PWD:/work $IMAGE"), (1, 1));
    assert_eq!(
        workspace_check(
            "docker run -v $PWD:/work --mount type=binds,source=cache,target=/cache image",
        ),
        (1, 1)
    );
}

#[test]
fn workspace_current_directory_mounts_with_a_custom_working_directory_are_unknown() {
    for configured in [
        "      - working-directory: subdir\n        run: docker run -v $PWD:/work image",
        "      - run: docker run -v $PWD:/work image\n        working-directory: ${{ matrix.dir }}",
    ] {
        let source = format!("on: push\njobs:\n  build:\n    steps:\n{configured}\n");
        let value = serde_yaml::from_str(&source).unwrap();
        let (findings, unknown) =
            check_parsed_with_workspace(WORKFLOW, &source, &value, false, true);
        assert_eq!((findings.len(), unknown.len()), (0, 1), "{source}");
    }
    let source = "on: push\ndefaults:\n  run:\n    working-directory: subdir\njobs:\n  build:\n    steps:\n      - run: docker run -v ./src:/work image\n";
    let value = serde_yaml::from_str(source).unwrap();
    let (findings, unknown) = check_parsed_with_workspace(WORKFLOW, source, &value, false, true);
    assert_eq!((findings.len(), unknown.len()), (0, 1));
}

#[test]
fn workspace_opaque_shell_operand_option_forms_are_unknown_or_scanned() {
    for script in [
        "bash -cecho docker run -v $PWD:/work image",
        "bash -cx 'docker run -v $PWD:/work image'",
    ] {
        assert_eq!(workspace_check(script), (0, 1), "{script}");
    }
    assert_eq!(
        workspace_check("zsh --command 'docker run -v $PWD:/work image'"),
        (1, 0)
    );
    assert_eq!(
        workspace_check("bash -o pipefail -c 'docker run -v $PWD:/work image'"),
        (1, 0)
    );
    assert_eq!(
        workspace_check("command -v docker run -v $PWD:/work image"),
        (0, 0)
    );
    assert_eq!(
        workspace_check("sudo --unknown-flag pw $DOCKER run -v $PWD:/work image"),
        (0, 1)
    );
    assert_eq!(
        workspace_check("env -u \"$DROP\" docker run -v \"$PWD:/work\" image"),
        (1, 0)
    );
    assert_eq!(
        workspace_check("sudo -D /tmp sh -c 'docker run -v \"$PWD:/work\" image'"),
        (0, 1)
    );
    assert_eq!(
        workspace_check("sudo -D /tmp sh -c 'docker run -v \"$GITHUB_WORKSPACE:/work\" image'"),
        (1, 0)
    );
}
