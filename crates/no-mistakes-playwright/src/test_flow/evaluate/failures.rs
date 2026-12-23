use super::{nav_pass::NavCount, Effects, Path, RuleFinding, MAX_OBJECT_EXPANSIONS, RULE_ID};
pub(super) fn unchecked_navigation(
    root: &Path,
    file: &Path,
    line: u32,
    helper: Option<&str>,
) -> RuleFinding {
    let message = "Add an awaited web-first assertion on the destination before the next navigation on that page or the end of the test.";
    finding(
        root,
        file,
        line,
        &(message.to_string() + &navigated_by(helper)),
    )
}

fn navigated_by<'a>(helpers: impl IntoIterator<Item = &'a str>) -> String {
    let names = helpers
        .into_iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>();
    if names.is_empty() {
        String::new()
    } else {
        format!(" Navigated by helper {}.", names.join(", "))
    }
}

pub(super) fn disallowed_navigation_target(
    root: &Path,
    file: &Path,
    line: u32,
    target: &str,
    pattern: &str,
    helper: Option<&str>,
) -> RuleFinding {
    let message = format!("Navigation target `{target}` matches disallowed pattern `{pattern}`.");
    finding(root, file, line, &(message + &navigated_by(helper)))
}

pub(super) fn too_many_navigations(
    root: &Path,
    file: &Path,
    line: u32,
    count: NavCount,
    limit: usize,
    helpers: &std::collections::BTreeSet<std::sync::Arc<str>>,
) -> RuleFinding {
    let message = match count {
        NavCount::Exact(count) => format!(
            "This test performs {count} programmatic navigations on a path, exceeding maxNavigationsPerTest ({limit})."
        ),
        NavCount::Unbounded => format!(
            "This test performs programmatic navigations inside a loop, exceeding maxNavigationsPerTest ({limit})."
        ),
    };
    let helpers = navigated_by(helpers.iter().map(AsRef::as_ref));
    finding(root, file, line, &(message + &helpers))
}

pub(super) fn describe(statement: u32, reason: &str, call: Option<&str>) -> String {
    let mut full = format!("{reason} at the statement on line {statement}");
    if let Some(call) = call {
        full.push_str(&format!(", in the call to `{call}`"));
    }
    full
}

impl Effects {
    pub(super) fn failure_reason(&self, statement: u32, reason: &str) -> String {
        if self.object_expansions > MAX_OBJECT_EXPANSIONS {
            return format!("exceeded the page-object evaluation limit of {MAX_OBJECT_EXPANSIONS}");
        }
        describe(statement, reason, self.call.as_deref())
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
