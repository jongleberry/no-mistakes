use super::{Effects, Path, RuleFinding, MAX_OBJECT_EXPANSIONS, RULE_ID};
pub(super) fn unchecked_navigation(root: &Path, file: &Path, line: u32) -> RuleFinding {
    finding(root, file, line, "Add an awaited web-first assertion on the destination before the next navigation on that page or the end of the test.")
}

impl Effects {
    pub(super) fn failure_reason(&self, statement: u32, reason: &str) -> String {
        if self.object_expansions > MAX_OBJECT_EXPANSIONS {
            return format!("exceeded the page-object evaluation limit of {MAX_OBJECT_EXPANSIONS}");
        }
        format!("{reason} at the statement on line {statement}")
    }
}

pub fn finding(root: &Path, file: &Path, line: u32, message: &str) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: crate::facts::paths::relative_string(root, file),
        line: line as usize,
        message: message.to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
