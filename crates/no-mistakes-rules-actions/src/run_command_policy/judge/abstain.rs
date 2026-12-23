//! Commands whose name or text cannot be read, so no policy can judge them.

use super::{dynamic, Hit, HitKind};
use crate::download_integrity::words::Word;
use crate::run_command_policy::matcher;
use crate::run_command_policy::options::CompiledOptions;

pub(in crate::run_command_policy) fn unanalyzable(
    line: usize,
    token: String,
    detail: String,
) -> Hit {
    Hit {
        line,
        kind: HitKind::Unanalyzable { token, detail },
    }
}

/// Whether the command `name` at `word` is one the policies must not judge.
pub(super) fn command(
    name: &str,
    word: &Word,
    command_dynamic: bool,
    line: usize,
    compiled: &CompiledOptions,
    hits: &mut Vec<Hit>,
) -> bool {
    if matcher::is_dynamic_word(word, command_dynamic) {
        if !dynamic::abstains_on_literal_script_path(&word.text, compiled) {
            let detail = format!(
                "invokes dynamic command `{}`, which cannot be statically checked against configured command policies. Call the command directly with a literal name.",
                word.text
            );
            hits.push(unanalyzable(line, word.text.clone(), detail));
        }
        return true;
    }
    if name == "eval" {
        hits.push(unanalyzable(
            line,
            "eval".to_string(),
            "invokes `eval`, which cannot be statically checked against configured command policies. Replace `eval` with a direct command invocation.".to_string(),
        ));
        return true;
    }
    false
}
