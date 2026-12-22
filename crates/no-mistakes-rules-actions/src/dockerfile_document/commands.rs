use parse_dockerfile::{Command, HealthcheckArguments, Instruction};
use tree_sitter::{Parser, Tree};

// The containerfile grammar can restart JSON recognition halfway through a
// continued shell command. Only hide brackets in parser-proven shell spans.
// Keep every offset intact so the original source still owns instruction text.
pub(super) fn recover(source: &str) -> Option<Tree> {
    let mut masked = None;
    for instruction in parse_dockerfile::parse_iter(source).ok()? {
        let mut instruction = instruction.ok()?;
        while let Instruction::Onbuild(trigger) = instruction {
            instruction = *trigger.instruction;
        }
        let command = match instruction {
            Instruction::Run(run) => run.arguments,
            Instruction::Cmd(cmd) => cmd.arguments,
            Instruction::Entrypoint(entry) => entry.arguments,
            Instruction::Healthcheck(check) => match check.arguments {
                HealthcheckArguments::Cmd { arguments, .. } => arguments,
                _ => continue,
            },
            _ => continue,
        };
        if let Command::Shell(shell) = command {
            if shell.value.contains('[') {
                let text = masked.get_or_insert_with(|| source.to_owned());
                text.replace_range(shell.span, &shell.value.replace('[', "_"));
            }
        }
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_containerfile::LANGUAGE.into())
        .ok()?;
    parser.parse(masked?, None)
}

// BuildKit rejects an otherwise valid JSON array containing non-strings.
// The grammar accepts these as shell commands and accepts an empty SHELL.
pub(super) fn invalid(node: tree_sitter::Node<'_>, source: &str) -> Option<usize> {
    match node.kind() {
        "shell_instruction" => {
            let array = node.named_child(0)?;
            (!array
                .named_children(&mut array.walk())
                .any(|n| n.kind() == "json_string"))
            .then_some(node.start_position().row + 1)
        }
        "run_instruction"
        | "cmd_instruction"
        | "entrypoint_instruction"
        | "healthcheck_instruction"
        | "onbuild_instruction" => node
            .named_children(&mut node.walk())
            .find_map(|child| invalid(child, source)),
        "shell_command" => {
            let raw = source[node.byte_range()].trim_start();
            if !raw.starts_with('[') {
                return None;
            }
            let array =
                serde_json::from_str::<Vec<serde_json::Value>>(&raw.replace("\\\n", "")).ok()?;
            array
                .iter()
                .any(|v| !v.is_string())
                .then_some(node.start_position().row + 1)
        }
        _ => None,
    }
}
