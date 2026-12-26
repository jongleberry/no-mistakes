use super::interpreter;

#[test]
fn reads_direct_and_env_shebangs_with_shared_options() {
    assert_eq!(interpreter("#!/bin/bash\n").as_deref(), Some("bash"));
    assert_eq!(interpreter("#!/usr/bin/bash\n").as_deref(), Some("bash"));
    assert_eq!(
        interpreter("#! /usr/local/bin/sh -e\n").as_deref(),
        Some("sh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S bash -eu\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/bin/env -vS -u BASH_ENV LANG=C bash\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env --split-string=-i /bin/bash -e\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -C /tmp -a mysh zsh\n").as_deref(),
        Some("zsh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -u bash zsh\n").as_deref(),
        Some("zsh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -C bash python3\n").as_deref(),
        Some("python3")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -a bash python3\n").as_deref(),
        Some("python3")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S --ignore-environment -- /bin/zsh\n").as_deref(),
        Some("zsh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -Szsh -f\n").as_deref(),
        Some("zsh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env --split-string='zsh -f'\n").as_deref(),
        Some("zsh -f")
    );
    assert_eq!(interpreter("#!/usr/bin/env --split-string=\n"), None);
    assert_eq!(interpreter("#!/usr/bin/env -S 'zsh\n"), None);
    assert_eq!(interpreter("#!/usr/bin/env --unknown-flag bash\n"), None);
    assert_eq!(
        interpreter("#!/usr/bin/env -- FOO=1 bash\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S --default-signal sh\n").as_deref(),
        Some("sh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S --ignore-signal=PIPE bash\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S FOO.BAR=1 sh\n").as_deref(),
        Some("sh")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S FOO.BAR=/bin/bash python3\n").as_deref(),
        Some("python3")
    );
    assert_eq!(
        interpreter("#!/bin/bash # don't edit\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S bash # don't edit\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S FOO=\"a # b\" bash # don't edit\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S FOO=\"a\\\"#b\" bash # don't edit\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S FOO=a\\ #b bash # don't edit\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S FOO=a#b bash\n").as_deref(),
        Some("bash")
    );
    assert_eq!(
        interpreter("#!/usr/bin/env -S python3 # don't edit\n").as_deref(),
        Some("python3")
    );
    assert_eq!(interpreter("echo hi\n"), None);
    assert_eq!(interpreter("#!bash\n"), None);
}
