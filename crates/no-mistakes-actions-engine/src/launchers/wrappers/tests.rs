use super::{
    env_split_string, read_wrappers, EnvEffect, FolderStep, UnreadWrapper, WrapperOutcome,
    WrapperWord,
};

fn words<'a>(items: &'a [&'a str]) -> Vec<WrapperWord<'a>> {
    items
        .iter()
        .map(|text| WrapperWord {
            text,
            dynamic: text.contains('$') || text.contains("${{"),
            may_split: (text.contains('$') && !text.contains('"')) || text.contains("${{"),
        })
        .collect()
}

#[test]
fn skips_common_wrappers_and_collects_env_effects() {
    let input = words(&[
        "env",
        "-i",
        "-u",
        "NPM_TOKEN",
        "-a",
        "mycmd",
        "TOKEN=$NPM_TOKEN",
        "docker",
    ]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&input) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 7);
    assert_eq!(
        wrapped.env_effects,
        vec![
            EnvEffect::Clear,
            EnvEffect::Unset("NPM_TOKEN".to_owned()),
            EnvEffect::Set {
                name: "TOKEN".to_owned(),
                word_index: Some(6),
            },
        ]
    );

    let sudo = words(&["sudo", "--prompt", "pw", "docker", "run"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&sudo) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 3);

    let chained = words(&[
        "nohup",
        "exec",
        "-c",
        "-a",
        "alt",
        "/usr/bin/time",
        "-o",
        "t.log",
        "docker",
    ]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&chained) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 8);
    assert_eq!(wrapped.env_effects, vec![EnvEffect::Clear]);
}

#[test]
fn handles_env_split_string_and_reports_unread_forms() {
    assert_eq!(env_split_string("-vS"), Some((false, None)));
    assert_eq!(env_split_string("-iS"), Some((true, None)));
    assert_eq!(env_split_string("-uS"), None);
    assert_eq!(
        env_split_string("--split-string=A=1"),
        Some((false, Some("A=1")))
    );

    let assign_split = words(&["env", "-S", "A=1", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&assign_split) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 3);
    assert_eq!(
        wrapped.env_effects,
        vec![EnvEffect::Set {
            name: "A".to_owned(),
            word_index: None,
        }]
    );

    let cmd_split = words(&["env", "-S", "docker run -p 1:2 pg"]);
    assert_eq!(
        read_wrappers(&cmd_split),
        WrapperOutcome::Unread(UnreadWrapper {
            wrapper: "env",
            token: "-S",
            token_index: 1,
        })
    );

    let unknown = words(&["sudo", "--unknown-flag", "pw", "docker"]);
    assert_eq!(
        read_wrappers(&unknown),
        WrapperOutcome::Unread(UnreadWrapper {
            wrapper: "sudo",
            token: "--unknown-flag",
            token_index: 1,
        })
    );

    let dyn_unset = words(&["env", "-u", "$NAME", "docker"]);
    assert_eq!(
        read_wrappers(&dyn_unset),
        WrapperOutcome::Unread(UnreadWrapper {
            wrapper: "env",
            token: "-u",
            token_index: 1,
        })
    );

    let lookup = words(&["command", "-v", "docker"]);
    assert_eq!(read_wrappers(&lookup), WrapperOutcome::NoCommand);
}

#[test]
fn tracks_env_folders_and_sudo_assignments_before_double_dash() {
    let input = words(&[
        "env",
        "--chdir=\"app\"",
        "-C\"sub\"",
        "sudo",
        "FOO=1",
        "--",
        "docker",
    ]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&input) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 6);
    assert_eq!(wrapped.folders, vec![FolderStep::Path("sub".to_owned())]);
    assert_eq!(
        wrapped.env_effects,
        vec![EnvEffect::Set {
            name: "FOO".to_owned(),
            word_index: Some(4),
        }]
    );

    let nested = words(&["env", "-C", "app", "env", "-C", "sub", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&nested) else {
        panic!("expected command");
    };
    assert_eq!(
        wrapped.folders,
        vec![
            FolderStep::Path("app".to_owned()),
            FolderStep::Path("sub".to_owned())
        ]
    );

    let override_split = words(&["env", "-S", "-C app", "-C", "sub", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&override_split) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.folders, vec![FolderStep::Path("sub".to_owned())]);

    let dyn_chdir = words(&["env", "--chdir=\"$DIR\"", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&dyn_chdir) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 2);
    assert_eq!(wrapped.folders, vec![FolderStep::Unknown]);

    let dyn_user = words(&["sudo", "--user=\"$USER\"", "--stdin", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&dyn_user) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 3);

    let dyn_short_user = words(&["sudo", "-u$(id -un)", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&dyn_short_user) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 2);

    let dotted_env = words(&["env", "a.b=1", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&dotted_env) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 2);
    assert_eq!(
        wrapped.env_effects,
        vec![EnvEffect::Set {
            name: "a.b".to_owned(),
            word_index: Some(1),
        }]
    );

    let dotted_split = words(&["env", "-S", "a.b=1", "docker"]);
    let WrapperOutcome::Command(wrapped) = read_wrappers(&dotted_split) else {
        panic!("expected command");
    };
    assert_eq!(wrapped.command_index, 3);
    assert_eq!(
        wrapped.env_effects,
        vec![EnvEffect::Set {
            name: "a.b".to_owned(),
            word_index: None,
        }]
    );
}

#[test]
fn covers_dynamic_bare_env_split_and_extra_wrappers() {
    assert_eq!(
        read_wrappers(&words(&["$DOCKER", "run"])),
        WrapperOutcome::Command(super::WrappedCommand {
            command_index: 0,
            folders: Vec::new(),
            env_effects: Vec::new(),
        })
    );
    assert_eq!(
        read_wrappers(&words(&["env", "$OPTS", "docker"])),
        WrapperOutcome::Unread(UnreadWrapper {
            wrapper: "env",
            token: "$OPTS",
            token_index: 1,
        })
    );
    for dyn_cmd in [vec!["env", "$CMD"], vec!["env", "$DIR/run.sh", "arg"]] {
        let WrapperOutcome::Command(w) = read_wrappers(&words(&dyn_cmd)) else {
            panic!("expected command for {dyn_cmd:?}");
        };
        assert_eq!(w.command_index, 1, "{dyn_cmd:?}");
    }
    for bare in [vec!["env", "-S"], vec!["env", "-u"]] {
        let WrapperOutcome::Command(w) = read_wrappers(&words(&bare)) else {
            panic!("expected command for {bare:?}");
        };
        assert_eq!(w.command_index, 2, "{bare:?}");
    }
    let WrapperOutcome::Command(cleared) = read_wrappers(&words(&[
        "env",
        "-",
        "--ignore-environment",
        "--unset=FOO",
        "-uBAR",
        "docker",
    ])) else {
        panic!("expected command");
    };
    assert_eq!(cleared.command_index, 5);
    assert_eq!(
        cleared.env_effects,
        vec![
            EnvEffect::Clear,
            EnvEffect::Clear,
            EnvEffect::Unset("FOO".to_owned()),
            EnvEffect::Unset("BAR".to_owned()),
        ]
    );
    for bad in [
        vec!["env", "--unset=$VAR", "docker"],
        vec!["env", "-u$VAR", "docker"],
        vec!["env", "-S", "$ARGS", "docker"],
        vec!["env", "-S", "-S x", "docker"],
        vec!["env", "-S", "-u", "docker"],
        vec!["env", "-zS", "A=1", "docker"],
    ] {
        assert!(
            matches!(read_wrappers(&words(&bad)), WrapperOutcome::Unread(_)),
            "expected unread for {bad:?}"
        );
    }
    let WrapperOutcome::Command(i_split) = read_wrappers(&words(&["env", "-iS", "A=1", "docker"]))
    else {
        panic!("expected command");
    };
    assert_eq!(
        i_split.env_effects,
        vec![
            EnvEffect::Clear,
            EnvEffect::Set {
                name: "A".to_owned(),
                word_index: None,
            }
        ]
    );
    let WrapperOutcome::Command(folder_split) =
        read_wrappers(&words(&["env", "-S", "-C app -u FOO", "docker"]))
    else {
        panic!("expected command");
    };
    assert_eq!(
        folder_split.folders,
        vec![FolderStep::Path("app".to_owned())]
    );
    assert_eq!(
        folder_split.env_effects,
        vec![EnvEffect::Unset("FOO".to_owned())]
    );

    let WrapperOutcome::Command(timed) = read_wrappers(&words(&["time", "FOO=1", "docker"])) else {
        panic!("expected command");
    };
    assert_eq!(timed.command_index, 2);
    let WrapperOutcome::Command(timed_p) = read_wrappers(&words(&["time", "-p", "docker"])) else {
        panic!("expected command");
    };
    assert_eq!(timed_p.command_index, 2);
    assert_eq!(
        read_wrappers(&words(&["time", "-o", "t.log", "docker"])),
        WrapperOutcome::Unread(UnreadWrapper {
            wrapper: "time",
            token: "-o",
            token_index: 1,
        })
    );
    let WrapperOutcome::Command(ext_time) =
        read_wrappers(&words(&["/usr/bin/time", "-o", "t.log", "docker"]))
    else {
        panic!("expected command");
    };
    assert_eq!(ext_time.command_index, 3);
    let WrapperOutcome::Command(quoted_unset) =
        read_wrappers(&words(&["env", "-u", "\"$DROP\"", "docker"]))
    else {
        panic!("expected command");
    };
    assert_eq!(quoted_unset.command_index, 3);
    assert_eq!(quoted_unset.env_effects, vec![EnvEffect::Unknown]);
    for extra in [
        vec!["builtin", "docker"],
        vec!["noglob", "docker"],
        vec!["exec", "-a", "foo", "docker"],
    ] {
        let WrapperOutcome::Command(w) = read_wrappers(&words(&extra)) else {
            panic!("expected command for {extra:?}");
        };
        assert_eq!(w.command_index, extra.len() - 1, "{extra:?}");
    }
}
