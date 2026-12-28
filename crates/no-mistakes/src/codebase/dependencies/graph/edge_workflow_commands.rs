fn static_command_segments(input: &str) -> Vec<Vec<String>> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if escaped {
            current.push(character);
            escaped = false;
            index += 1;
            continue;
        }
        if character == '\\' && quote != Some('\'') {
            escaped = true;
            current.push(character);
            index += 1;
            continue;
        }
        if matches!(character, '\'' | '"') {
            if quote == Some(character) {
                quote = None;
            } else if quote.is_none() {
                quote = Some(character);
            }
            current.push(character);
            index += 1;
            continue;
        }
        let comment = quote.is_none()
            && character == '#'
            && (current.is_empty() || current.chars().last().is_some_and(char::is_whitespace));
        if comment {
            if push_static_segment(&mut segments, &current) {
                return segments;
            }
            current.clear();
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            index += usize::from(index < chars.len());
            continue;
        }
        let paired_separator = quote.is_none()
            && matches!(character, '&' | '|')
            && chars.get(index + 1) == Some(&character);
        let separator = quote.is_none() && (character == '\n' || character == ';');
        if paired_separator || separator {
            if push_static_segment(&mut segments, &current) {
                return segments;
            }
            current.clear();
            index += usize::from(paired_separator) + 1;
            continue;
        }
        current.push(character);
        index += 1;
    }
    push_static_segment(&mut segments, &current);
    segments
}

/// Returns true when later commands share an unknown changed directory.
fn push_static_segment(segments: &mut Vec<Vec<String>>, segment: &str) -> bool {
    let segment = segment.trim();
    if segment.is_empty()
        || segment.contains('|')
        || segment.contains("$(")
        || segment.contains('`')
    {
        return false;
    }
    if let Some(words) = shellish_literal_words(segment) {
        // Only Bun builds consume every positional word. Preserve the existing
        // literal interpretation of other runners and their arguments.
        if segment.contains(['<', '>', '&']) && is_bun_build(&words) {
            let parsed = no_mistakes_actions_engine::download_integrity::words::parse_ordered(
                segment, true, false,
            );
            for command in parsed.commands {
                let words = command.words.into_iter().map(|word| word.text).collect();
                if push_workflow_words(segments, words) {
                    return true;
                }
            }
            return false;
        }
        return push_workflow_words(segments, words);
    }
    false
}

fn is_bun_build(words: &[String]) -> bool {
    let mut command = words
        .iter()
        .map(String::as_str)
        .skip_while(|word| is_environment_assignment(word));
    command.next() == Some("bun")
        && matches!(no_mistakes_actions_engine::bun::bun_input(command), Ok(Some(input)) if input.build)
}

fn push_workflow_words(segments: &mut Vec<Vec<String>>, words: Vec<String>) -> bool {
    if words
        .iter()
        .find(|word| !is_environment_assignment(word))
        .is_some_and(|word| word == "cd")
    {
        return true;
    }
    if !words.is_empty() {
        segments.push(words);
    }
    false
}

fn shellish_literal_words(input: &str) -> Option<Vec<String>> {
    let words = crate::codebase::command_lex::words::split_quoted_words(
        input,
        crate::codebase::command_lex::words::Whitespace::Unicode,
    )?;
    // Bun build accepts multiple positional entries. Keep shell syntax out of
    // those arguments while quotes and attached redirects are still available.
    if input.contains(['<', '>', '&'])
        && words.iter().find(|word| !is_environment_assignment(word)).is_some_and(|word| word == "bun")
    {
        let commands = no_mistakes_actions_engine::shell_words::commands(input);
        return commands.commands.into_iter().next().map(|command| {
            command.into_iter().map(|word| word.text).collect()
        });
    }
    Some(words)
}

fn is_static_path_token(token: &str) -> bool {
    !token.is_empty()
        && !token
            .chars()
            .any(|character| matches!(character, '$' | '`' | '*' | '?' | '[' | ']' | '{' | '}'))
}

fn is_environment_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .all(|character| character == '_' || character.is_ascii_alphanumeric())
        && name
            .chars()
            .next()
            .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
}

include!("edge_workflow_command_targets.rs");
