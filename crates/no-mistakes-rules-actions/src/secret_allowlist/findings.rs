use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn disallowed(
    rel: &str,
    line: usize,
    target: &str,
    secret_name: &str,
    caller: Option<&str>,
) -> RuleFinding {
    let context = match caller {
        Some(caller) => {
            format!("called by `{caller}` references secret `{secret_name}` outside its allowlist")
        }
        None => format!("references secret `{secret_name}` outside the configured allowlist"),
    };
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: {context}. Remove `secrets.{secret_name}` or add `{secret_name}` to `options.allowed`."
        ),
        import: None,
        target: Some(target.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn inherit_disallowed(rel: &str, line: usize, job_id: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: job `{job_id}` uses `secrets: inherit`, which forwards all repository secrets outside the configured allowlist. Pass only allowlisted secrets explicitly."
        ),
        import: None,
        target: Some(job_id.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub fn unresolved(rel: &str, line: usize, target: &str, reason: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: cannot verify secret allowlist ({reason}). Use static `secrets.<NAME>` expressions and literal YAML mappings."
        ),
        import: None,
        target: Some(target.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

impl super::options::Allow<'_> {
    pub(super) fn explain(self, mut finding: RuleFinding) -> RuleFinding {
        if let Self::Unlisted(path) = self {
            finding.message.push_str(&format!(" Workflow `{path}` has no entry in `options.allowed`. Add an entry with the secrets it needs, or `[]` for none."));
        }
        finding
    }
}
