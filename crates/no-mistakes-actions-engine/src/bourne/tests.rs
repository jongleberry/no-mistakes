use super::is_bourne_shell;

#[test]
fn env_is_read_as_the_shell_it_starts() {
    for template in [
        "bash",
        "/bin/sh -e {0}",
        "env bash {0}",
        "/usr/bin/env bash {0}",
        "/usr/bin/env /bin/bash -e {0}",
        "env -i LANG=C sh {0}",
        "env -u CI -C work bash {0}",
        "env --unset=CI -- bash {0}",
        "env -S bash -e {0}",
        "env --split-string bash -e {0}",
    ] {
        assert!(is_bourne_shell(template), "{template}");
    }
}

#[test]
fn other_programs_are_not_bourne() {
    for template in [
        "",
        "pwsh",
        "python3 {0}",
        "env",
        "env LANG=C",
        "env python3 {0}",
        "env -u bash python3 {0}",
        // An option that is not known may take the next word.
        "env --unknown bash {0}",
    ] {
        assert!(!is_bourne_shell(template), "{template}");
    }
}
