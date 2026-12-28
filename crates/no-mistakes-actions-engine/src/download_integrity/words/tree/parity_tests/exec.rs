use crate::download_integrity::words::{self, Dialect};

#[test]
fn exec_redirects_agree_for_special_parameters_and_backticks() {
    use words::Redirect::{None, Possible};
    let fixture = include_str!("../../../../../fixtures/bash-tree-adapter/empty-exec.sh");
    for parsed in [
        super::super::parse_step_bourne(fixture, false, false),
        words::scan::run(fixture, false, false, false, Dialect::Bourne),
    ] {
        let expected = [
            Possible, Possible, Possible, Possible, None, None, None, None, None, None, None, None,
            None, Possible,
        ];
        assert_eq!(parsed.commands.len(), expected.len());
        for (command, redirect) in parsed.commands.iter().zip(expected) {
            assert!(
                command.redirects_shell == redirect,
                "{}",
                command.words[1].text
            );
        }
    }
}
