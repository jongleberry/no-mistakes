use crate::download_integrity::words;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CompoundKind {
    Brace,
    If,
    Loop,
    Case,
}

fn compound_open(text: &str) -> Option<CompoundKind> {
    match text {
        "{" => Some(CompoundKind::Brace),
        "if" => Some(CompoundKind::If),
        "while" | "until" | "for" => Some(CompoundKind::Loop),
        "case" => Some(CompoundKind::Case),
        _ => None,
    }
}

fn compound_close(text: &str) -> Option<CompoundKind> {
    match text {
        "}" => Some(CompoundKind::Brace),
        "fi" => Some(CompoundKind::If),
        "done" => Some(CompoundKind::Loop),
        "esac" => Some(CompoundKind::Case),
        _ => None,
    }
}

fn skip_function_header(words: &[words::Word], index: usize) -> Option<(usize, bool)> {
    let text = words[index].text.as_str();
    if text == "function" {
        let name = words.get(index + 1)?;
        if words.get(index + 2).is_some_and(|next| next.text == "()") {
            return Some((index + 3, false));
        }
        return Some((index + 2, name.text.ends_with("(){")));
    }
    if !text.starts_with('-') {
        if text.len() > 2 && text.ends_with("()") {
            return Some((index + 1, false));
        }
        if text.len() > 3 && text.ends_with("(){") {
            return Some((index + 1, true));
        }
        if words.get(index + 1).is_some_and(|next| next.text == "()")
            && words
                .get(index + 2)
                .is_some_and(|body| matches!(body.text.as_str(), "{" | "("))
        {
            return Some((index + 2, false));
        }
    }
    None
}

fn close_compound(
    kind: CompoundKind,
    index: usize,
    pipes_to_next: bool,
    starts: &mut Vec<(CompoundKind, usize, bool)>,
    groups: &mut [Vec<(usize, bool)>],
) {
    let Some((_, start, receives_pipe)) = starts.pop_if(|&mut (open_kind, _, _)| open_kind == kind)
    else {
        return;
    };
    if !pipes_to_next && !receives_pipe {
        return;
    }
    let end = if kind == CompoundKind::Brace {
        index
    } else {
        index + 1
    };
    groups[start].push((end, !pipes_to_next));
}

fn scan_command_groups(
    index: usize,
    command: &words::Command,
    commands: &[words::Command],
    starts: &mut Vec<(CompoundKind, usize, bool)>,
    groups: &mut [Vec<(usize, bool)>],
) {
    let mut seen_prefix = false;
    let mut word_idx = 0;
    while word_idx < command.words.len() {
        let text = command.words[word_idx].text.as_str();
        if matches!(text, "time" | "!") {
            word_idx += 1;
            continue;
        }
        if matches!(text, "then" | "do" | "else" | "elif" | "(") {
            seen_prefix = true;
            word_idx += 1;
            continue;
        }
        if let Some((next_idx, opens_brace)) = skip_function_header(&command.words, word_idx) {
            if opens_brace {
                starts.push((CompoundKind::Brace, index, false));
            }
            seen_prefix = true;
            word_idx = next_idx;
            continue;
        }
        if let Some(kind) = compound_open(text) {
            let receives_pipe = !seen_prefix && index > 0 && commands[index - 1].pipes_to_next;
            starts.push((kind, index, receives_pipe));
            seen_prefix = true;
            word_idx += 1;
            continue;
        }
        if let Some(kind) = compound_close(text) {
            close_compound(kind, index, command.pipes_to_next, starts, groups);
            seen_prefix = true;
            word_idx += 1;
            continue;
        }
        break;
    }
}

pub(in super::super) fn pipeline_groups(
    commands: &[words::Command],
    subshells: &[(usize, usize)],
) -> Vec<Vec<(usize, bool)>> {
    let mut starts: Vec<(CompoundKind, usize, bool)> = Vec::new();
    let mut groups = vec![Vec::new(); commands.len()];
    for (index, command) in commands.iter().enumerate() {
        scan_command_groups(index, command, commands, &mut starts, &mut groups);
    }
    for ending in &mut groups {
        ending.reverse();
    }
    for &(start, end) in subshells {
        let start = commands
            .partition_point(|command| command.anchor <= start)
            .saturating_sub(1);
        let end = commands.partition_point(|command| command.anchor < end);
        if let Some(group) = groups.get_mut(start) {
            group.push((end, false));
            group.sort_by_key(|&(end, _)| std::cmp::Reverse(end));
        }
    }
    groups
}

pub(in super::super) fn mask_shell_delimiters<'a>(
    script: &'a str,
    subshells: &[(usize, usize)],
    case_patterns: &[(usize, usize)],
    case_substitutions: &[(usize, usize)],
) -> std::borrow::Cow<'a, str> {
    if subshells.is_empty() && case_patterns.is_empty() {
        return script.into();
    }
    let delimiters: std::collections::BTreeSet<_> = subshells
        .iter()
        .flat_map(|&(start, end)| [start, end - 1])
        .collect();
    let mut patterns = case_patterns.iter().peekable();
    let mut substitutions = case_substitutions.iter().peekable();
    script
        .chars()
        .enumerate()
        .map(|(offset, ch)| {
            while patterns.peek().is_some_and(|(_, end)| *end <= offset) {
                patterns.next();
            }
            if patterns.peek().is_some_and(|(_, end)| *end == offset + 1) {
                return ';';
            }
            while substitutions.peek().is_some_and(|(_, end)| *end <= offset) {
                substitutions.next();
            }
            let substitution = substitutions
                .peek()
                .is_some_and(|(start, _)| *start <= offset);
            let case_pattern = patterns.peek().is_some_and(|(start, _)| *start <= offset);
            if (case_pattern && !substitution && ch != '\n')
                || (delimiters.contains(&offset) && matches!(ch, '(' | ')'))
            {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>()
        .into()
}
