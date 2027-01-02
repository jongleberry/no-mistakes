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

#[test]
fn build_compile_options_collect_entrypoints_and_reject_unknown_or_missing_values() {
    let script = include_str!("../fixtures/bun/build-compile.sh");
    let parsed = commands(script);
    let results: Vec<_> = parsed
        .commands
        .iter()
        .map(|command| {
            let args: Vec<_> = command
                .iter()
                .skip(1)
                .map(|word| word.text.as_str())
                .collect();
            bun_input(args.iter().copied()).map(|opt| {
                opt.map(|input| {
                    std::iter::once(input.index)
                        .chain(input.additional)
                        .map(|index| args[index])
                        .collect::<Vec<_>>()
                })
            })
        })
        .collect();
    assert_eq!(
        results,
        [
            Ok(Some(vec!["scripts/first.ts", "scripts/second.ts"])),
            Ok(Some(vec!["scripts/first.ts", "scripts/third.ts"])),
            Ok(Some(vec!["scripts/fourth.ts"])),
            Err(2),
            Err(2),
        ]
    );
}
