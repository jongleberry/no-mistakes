use no_mistakes_actions_engine::download_integrity::words::{parse_step, Dialect};
use no_mistakes_actions_engine::shell_commands::parse_script;

#[test]
fn exec_curl_keeps_the_printed_url_on_an_unknown_runner() {
    let script = include_str!("../fixtures/shell-review/exec.sh");
    let parsed = parse_step(script, Dialect::AnyRunner, true, false);
    assert!(parsed.commands[0]
        .words
        .iter()
        .any(|word| word.text.starts_with("https://example.com/i.sh")));
}

#[test]
fn numbered_cat_only_disables_the_first_command_on_a_line() {
    let script = include_str!("../fixtures/shell-review/numbered.sh");
    let parsed = parse_script(script).unwrap();
    let saved: Vec<_> = parsed
        .commands
        .iter()
        .filter(|command| command.prints_arguments())
        .map(|command| command.saved_output)
        .collect();
    assert_eq!(saved, [true, false, true, false, false, true, true, true]);
}
