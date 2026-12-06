//! Bash and Zsh compatibility rule evaluation on caller-provided shell sources.

use no_mistakes_rule_kernel::finding::RuleFinding;

pub mod bash;
mod lex;
mod read_targets;
pub mod zsh;

pub use bash::RULE_ID as BASH_EMPTY_ARRAY_NOUNSET;
pub use zsh::RULE_ID as ZSH_READONLY_PARAMETER;

#[must_use]
pub fn format_finding(
    id: &str,
    file: &str,
    line: usize,
    target: &str,
    message: String,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: id.into(),
        file: file.into(),
        line,
        message,
        import: None,
        target: Some(target.into()),
    }
}

#[must_use]
pub fn format_message(bash: bool, target: &str) -> String {
    if bash {
        format!(
            "Array `{target}` can be empty. Bash before 4.4 treats an empty array as unbound under nounset. Wrap the quoted expansion in ${{{target}[@]+...}} to guard it and keep the original array selector."
        )
    } else {
        "Zsh reserves `status` as the read-only exit status. Rename the variable to `exit_status`."
            .into()
    }
}
