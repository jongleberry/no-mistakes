use no_mistakes_actions_engine::{bun::bun_input, shell_words::commands};

#[test]
fn test_filters_use_the_runner_directory_but_script_arguments_do_not() {
    let script = include_str!("../fixtures/bun/directory.sh");
    let parsed = commands(script);
    let directories: Vec<_> = parsed
        .commands
        .iter()
        .map(|command| {
            let args = command.iter().skip(1).map(|word| word.text.as_str());
            let input = bun_input(args).unwrap().unwrap();
            input.cwd.map(|(_, path)| path)
        })
        .collect();
    assert_eq!(directories, [Some("app"), Some("app"), None, None]);
}
