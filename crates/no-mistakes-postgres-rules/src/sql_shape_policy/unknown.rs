use super::{finding, Policy};
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn record<A>(
    rel: &str,
    mut push: impl FnMut(RuleFinding),
    file: &EmbeddedSqlFileFacts,
    opts: &Policy<A>,
) {
    for call in &file.calls {
        if opts.fail_unanalyzable && call.is_unanalyzable() {
            push(finding(
                rel,
                call.line.max(1) as usize,
                "executed SQL is not statically recoverable for shape policy",
                opts.shapes.unanalyzable_target(),
            ));
        }
    }
    for (index, fragment) in file.fragments.iter().enumerate() {
        if fragment.sql_text.is_none()
            && file.fragment_variants.get(index).is_none_or(Vec::is_empty)
            && opts.fail_standalone_unanalyzable
        {
            push(finding(
                rel,
                fragment.line.max(1) as usize,
                "builder SQL is not statically recoverable for shape policy",
                opts.shapes.unanalyzable_target(),
            ));
        }
    }
}
