use no_mistakes_rule_kernel::finding::RuleFinding;

pub const RULE_ID: &str = "swift-no-unguarded-darwin-import";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proof<'a> {
    None,
    All,
    Modules(Vec<&'a str>),
}

impl<'a> Proof<'a> {
    pub fn covers(&self, module: &str) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Modules(modules) => modules.contains(&module),
        }
    }

    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::All, _) | (_, Self::All) => Self::All,
            (Self::None, rhs) => rhs,
            (lhs, Self::None) => lhs,
            (Self::Modules(mut lhs), Self::Modules(rhs)) => {
                for m in rhs {
                    if !lhs.contains(&m) {
                        lhs.push(m);
                    }
                }
                Self::Modules(lhs)
            }
        }
    }

    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::None, _) | (_, Self::None) => Self::None,
            (Self::All, rhs) => rhs,
            (lhs, Self::All) => lhs,
            (Self::Modules(lhs), Self::Modules(rhs)) => {
                let shared: Vec<_> = lhs.into_iter().filter(|m| rhs.contains(m)).collect();
                if shared.is_empty() {
                    Self::None
                } else {
                    Self::Modules(shared)
                }
            }
        }
    }
}

pub fn evaluate(
    file: &str,
    line: usize,
    module: &str,
    guards: &[Proof<'_>],
    modules: &std::collections::HashSet<String, impl std::hash::BuildHasher>,
    scope_uncertainty: Option<&str>,
    hint: Option<&str>,
) -> Option<RuleFinding> {
    if !modules.contains(module) || guards.iter().any(|proof| proof.covers(module)) {
        return None;
    }
    let fix =
        format!("Wrap the {module} import and the tests that use it in `#if canImport({module})`.");
    let (mut message, target) = match scope_uncertainty {
        Some(reason) => (
            format!(
                "Cannot verify whether this file belongs to a portable SwiftPM test target ({reason}). {fix}"
            ),
            Some("unanalyzable".to_owned()),
        ),
        None if guards.is_empty() => (fix, None),
        None => (
            format!("Cannot verify that this compilation branch guards the {module} import. {fix}"),
            Some("unanalyzable".to_owned()),
        ),
    };
    if let Some(hint) = hint {
        message.push(' ');
        message.push_str(hint);
    }
    Some(RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message,
        import: None,
        target,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
