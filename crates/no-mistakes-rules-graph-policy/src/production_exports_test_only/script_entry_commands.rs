use no_mistakes_core::codebase::command_lex::words::{split_quoted_words, Whitespace};
use std::path::Path;

pub(super) fn command_segments(script: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut chars = script.chars().peekable();
    while let Some(character) = chars.next() {
        if let Some(open) = quote {
            current.push(character);
            if character == open {
                quote = None;
            }
            continue;
        }
        if character == '\'' || character == '"' {
            quote = Some(character);
            current.push(character);
            continue;
        }
        let paired = matches!(character, '&' | '|') && chars.peek() == Some(&character);
        if paired || matches!(character, '|' | ';' | '\n') {
            if paired {
                chars.next();
            }
            push_segment(&mut segments, &mut current);
            continue;
        }
        current.push(character);
    }
    push_segment(&mut segments, &mut current);
    segments
}

fn push_segment(segments: &mut Vec<String>, current: &mut String) {
    if current.trim().is_empty() {
        current.clear();
    } else {
        segments.push(std::mem::take(current));
    }
}

const VALUE_FLAGS: &[&str] = &[
    "-o",
    "-c",
    "--outfile",
    "--outdir",
    "--out-dir",
    "--out",
    "--format",
    "--platform",
    "--target",
    "--tsconfig",
];

pub(super) fn positional_entries(segment: &str) -> Vec<String> {
    let Some(words) = split_quoted_words(segment, Whitespace::Unicode) else {
        return Vec::new();
    };
    let mut words = words.into_iter();
    let bundler = words
        .find(|word| !is_environment_assignment(word))
        .is_some_and(|word| is_bundler(&word));
    let mut skip_value = false;
    let mut input_value = false;
    let mut entries = Vec::new();
    for word in words {
        if skip_value {
            skip_value = false;
            continue;
        }
        if input_value {
            input_value = false;
            if is_code_path(&word) {
                entries.push(word);
            }
            continue;
        }
        // Explicit config inputs consume the module even outside bundler commands.
        if word == "--config" || (bundler && word == "--inject") {
            input_value = true;
            continue;
        }
        if let Some(path) = word.strip_prefix("--config=") {
            if is_code_path(path) {
                entries.push(path.to_owned());
            }
            continue;
        }
        if !bundler {
            continue;
        }
        if let Some(path) = word
            .strip_prefix("--inject:")
            .or_else(|| word.strip_prefix("--inject="))
        {
            if is_code_path(path) {
                entries.push(path.to_owned());
            }
            continue;
        }
        if is_environment_assignment(&word) || word.starts_with('-') {
            if !word.contains('=') && VALUE_FLAGS.contains(&word.as_str()) {
                skip_value = true;
            }
            continue;
        }
        if is_code_path(&word) {
            entries.push(word);
        }
    }
    entries
}

fn is_bundler(word: &str) -> bool {
    matches!(
        command_base(word),
        "esbuild" | "tsup" | "vite" | "rollup" | "webpack" | "wrangler"
    )
}

fn command_base(word: &str) -> &str {
    Path::new(word)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(word)
}

fn is_code_path(word: &str) -> bool {
    Path::new(word)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            no_mistakes_core::codebase::ts_source::TS_JS_EXTENSIONS.contains(&extension)
        })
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
