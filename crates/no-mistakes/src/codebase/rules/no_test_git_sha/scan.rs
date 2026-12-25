use super::{CompiledOptions, RULE_ID};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn scan_sha_lines(
    root: &Path,
    path: &Path,
    content: &str,
    options: &CompiledOptions,
) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    content
        .lines()
        .enumerate()
        .flat_map(|(index, line_text)| {
            let line = index + 1;
            let matches: Vec<_> = options
                .sha
                .find_iter(line_text)
                .filter(|matched| {
                    let bytes = line_text.as_bytes();
                    (matched.start() == 0 || !bytes[matched.start() - 1].is_ascii_hexdigit())
                        && (matched.end() == bytes.len() || !bytes[matched.end()].is_ascii_hexdigit())
                })
                .collect();
            if matches.is_empty() {
                return Vec::new();
            }
            let contexts = options.contexts.iter().map(|context| context.is_match(line_text));
            let suppressed = if let Some(audit) = &options.audit {
                audit.audit.usage.suppress(contexts)
            } else {
                contexts.into_iter().any(|matched| matched)
            };
            if suppressed {
                return Vec::new();
            }
            matches
                .into_iter()
                .map(|_| RuleFinding {
                    causes: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: file.clone(),
                    line,
                    message: format!(
                        "{file}:{line}: test source embeds a full Git SHA; assert a generated or SHA-shaped ref instead"
                    ),
                    import: None,
                    target: None,
                    uncovered_lines: Vec::new(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
