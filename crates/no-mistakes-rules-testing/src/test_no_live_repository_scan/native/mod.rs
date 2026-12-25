use super::config::{Language, Options};
use super::rust::UNRESOLVED;
use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod csharp;
mod csharp_eval;
mod csharp_locals;
mod csharp_names;
mod go;
mod go_assign;
mod go_eval;
mod swift;
mod swift_eval;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PathKind {
    // Depth 0 means outside a fixture dir; >= 1 means inside a fixture dir.
    Root(&'static str, usize),
    WildcardRoot(&'static str),
    OwnedTemp(usize),
    Unresolved,
    Other,
    FileManager,
}

impl PathKind {
    pub(super) fn is_live(self) -> Option<&'static str> {
        match self {
            Self::Root(origin, 0) | Self::WildcardRoot(origin) => Some(origin),
            Self::Unresolved => Some(UNRESOLVED),
            Self::Root(..) | Self::OwnedTemp(_) | Self::Other | Self::FileManager => None,
        }
    }
}

fn assign(
    node: tree_sitter::Node<'_>,
    source: &str,
    locals: &mut std::collections::HashMap<String, PathKind>,
    eval: impl FnOnce(tree_sitter::Node<'_>, &std::collections::HashMap<String, PathKind>) -> PathKind,
) {
    let (Some(lhs), Some(rhs)) = (
        node.named_child(0),
        node.named_children(&mut node.walk()).last(),
    ) else {
        return;
    };
    let name = &source[lhs.byte_range()];
    if locals.contains_key(name) {
        let conditional = std::iter::successors(node.parent(), |n| n.parent())
            .take_while(|n| !matches!(n.kind(), "function_declaration" | "method_declaration"))
            .any(|n| {
                matches!(
                    n.kind(),
                    "if_statement" | "switch_statement" | "while_statement" | "for_statement"
                )
            });
        let value = if conditional {
            PathKind::Unresolved
        } else {
            eval(rhs, locals)
        };
        locals.insert(name.to_owned(), value);
    }
}

pub fn scan_source(
    language: Language,
    display: String,
    source: &str,
    options: &Options,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let fixture_dirs = options.fixture_dirs();
    match language {
        Language::Go => go::scan(&display, source, &fixture_dirs),
        Language::Csharp => csharp::scan(&display, source, &fixture_dirs),
        Language::Swift => swift::scan(&display, source, &fixture_dirs),
        Language::Rust => super::rust::scan_source(display, source, options),
        Language::Typescript => (Vec::new(), Vec::new()),
    }
}

pub(super) fn extend(base: PathKind, suffix: &str, dirs: &[&str]) -> PathKind {
    match base {
        PathKind::Root(origin, mut depth) => {
            for seg in suffix.split(['/', '\\']) {
                match seg {
                    "" | "." => {}
                    ".." => depth = depth.saturating_sub(1),
                    _ if depth == 0 && seg.contains(['*', '?', '[', '{']) => {
                        return PathKind::WildcardRoot(origin);
                    }
                    _ if depth > 0 || dirs.contains(&seg) => depth += 1,
                    _ => {}
                }
            }
            PathKind::Root(origin, depth)
        }
        PathKind::OwnedTemp(mut depth) => {
            for seg in suffix.split(['/', '\\']) {
                match seg {
                    "" | "." => {}
                    ".." => {
                        if depth == 0 {
                            return PathKind::Root("parent of owned temp dir", 0);
                        }
                        depth -= 1;
                    }
                    _ => depth += 1,
                }
            }
            PathKind::OwnedTemp(depth)
        }
        other => other,
    }
}

pub(super) fn classify_literal(raw: &str, dirs: &[&str]) -> PathKind {
    let trimmed = raw.trim();
    if trimmed == "." || trimmed == ".." || trimmed.starts_with("./") || trimmed.starts_with("../")
    {
        return extend(PathKind::Root("relative live path", 0), trimmed, dirs);
    }
    let ext = extend(PathKind::Root("path literal", 0), trimmed, dirs);
    if matches!(ext, PathKind::Root(_, 1..)) {
        ext
    } else if trimmed.starts_with('/') {
        PathKind::Other
    } else {
        extend(PathKind::Root("relative live path", 0), trimmed, dirs)
    }
}

pub(super) fn finding(display: &str, line: usize, subject: &str, origin: &str) -> RuleFinding {
    let is_unresolved = origin == UNRESOLVED;
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: display.to_string(),
        line: line.max(1),
        target: Some(if is_unresolved {
            UNRESOLVED.to_string()
        } else {
            subject.to_string()
        }),
        message: if is_unresolved {
            format!(
                "{UNRESOLVED}: `{subject}` enumerates a directory whose root cannot be proven bounded. Pass a fixture path or an owned temporary directory."
            )
        } else {
            format!(
                "`{subject}` enumerates live repository path ({origin}). Use a bounded fixture directory or an owned temporary directory instead."
            )
        },
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn unanalyzable(display: &str, line: usize, reason: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: display.to_string(),
        line: line.max(1),
        target: Some("unanalyzable".to_string()),
        message: reason,
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
