use crate::shell_words::{commands, Word};

pub(in crate::pr_diff_range) struct Script<'a> {
    pub source: &'a str,
    pub commands: Vec<Vec<Word>>,
    pub nested: Vec<Vec<Word>>,
    pub unread: Vec<(usize, String)>,
    pub exprs: Vec<String>,
}

impl<'a> Script<'a> {
    pub(in crate::pr_diff_range) fn new(source: &'a str, bourne: bool) -> Self {
        let (text, exprs) = super::super::exprs::extract(source);
        let mut commands = Vec::new();
        let mut nested = Vec::new();
        let mut unread = Vec::new();
        if let Some(parsed) = bourne
            .then(|| crate::shell_commands::parse_inventory(&text, false))
            .flatten()
        {
            let mut has_nested = vec![false; parsed.commands.len()];
            for command in &parsed.commands {
                if let Some(parent) = command.parent {
                    has_nested[parent] = true;
                }
            }
            let breaks: Vec<_> = text.match_indices('\n').map(|(i, _)| i).collect();
            for (index, command) in parsed.commands.into_iter().enumerate() {
                if command.words.is_empty()
                    || (command.prints_only() && !command.saved_output)
                    || (has_nested[index] && command.delegates_to_nested())
                {
                    continue;
                }
                // A saved command can be one quoted argument. Its flags are
                // not separate shell words until another command reads it.
                if command.saved_output {
                    for word in &command.words {
                        if word.text().contains(char::is_whitespace) {
                            let line = breaks.partition_point(|&i| i < word.offset) + 1;
                            unread.push((line, word.text().to_owned()));
                        }
                    }
                }
                let target = if command.range.is_some() {
                    &mut commands
                } else {
                    &mut nested
                };
                target.push(
                    command
                        .words
                        .into_iter()
                        .map(|word| Word {
                            line: breaks.partition_point(|&i| i < word.offset) + 1,
                            text: word.value.text,
                            dynamic: !word.literal,
                            unquoted_brace: false,
                        })
                        .collect(),
                );
            }
            for item in parsed.unread {
                let line = breaks.partition_point(|&i| i < item.value.offset(0)) + 1;
                unread.push((line, item.value.text));
            }
        } else {
            commands = fallback(&text);
        }
        Self {
            source,
            nested,
            unread,
            commands,
            exprs,
        }
    }
}

// Only the fallback has substitution delimiters attached to its words.
// The tree already supplies one argument per word, including quoted spaces.
fn fallback(text: &str) -> Vec<Vec<Word>> {
    commands(text)
        .commands
        .into_iter()
        .filter_map(|command| {
            let mut words: Vec<_> = command
                .iter()
                .flat_map(|word| {
                    word.text.split_whitespace().map(|piece| Word {
                        text: piece.trim_end_matches([')', '`']).to_string(),
                        ..word.clone()
                    })
                })
                .collect();
            let first = &mut words.first_mut()?.text;
            *first = first
                .rsplit("$(")
                .next()?
                .trim_start_matches(['`', '('])
                .to_string();
            Some(words)
        })
        .collect()
}
