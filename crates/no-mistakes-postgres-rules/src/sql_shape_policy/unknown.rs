use super::{finding, Policy};
use no_mistakes_postgres_engine::prepared::fragments::PreparedSqlFragment;
use no_mistakes_postgres_engine::rule_options::{unparsed_sql, unrecoverable_sql};
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;

/// A recovered fragment that was meant to be SQL and did not parse.
pub fn failed(fragment: &PreparedSqlFragment) -> bool {
    fragment.statements.parse_failed && !fragment.is_returned_non_statement()
}

pub fn record<A>(
    rel: &str,
    mut push: impl FnMut(Option<usize>, RuleFinding),
    file: &EmbeddedSqlFileFacts,
    opts: &Policy<A>,
) {
    for (index, call) in file.calls.iter().enumerate() {
        if opts.fail_unanalyzable && call.is_unanalyzable() {
            push(
                Some(index),
                finding(
                    rel,
                    call.line.max(1) as usize,
                    &unrecoverable_sql(
                        "executed SQL is not statically recoverable for shape policy",
                    ),
                    opts.shapes.unanalyzable_target(),
                ),
            );
        }
    }
    for (index, fragment) in file.fragments.iter().enumerate() {
        if fragment.sql_text.is_none()
            && file.fragment_variants.get(index).is_none_or(Vec::is_empty)
            && opts.fail_standalone_unanalyzable
        {
            push(
                None,
                builder(
                    rel,
                    fragment.line,
                    &unrecoverable_sql(
                        "builder SQL is not statically recoverable for shape policy",
                    ),
                    opts,
                ),
            );
        }
    }
}

/// A builder fragment whose SQL text is known but does not parse.
pub fn unparsed_builder<A>(rel: &str, line: u32, opts: &Policy<A>) -> RuleFinding {
    let message = unparsed_sql("builder SQL could not be parsed for shape policy");
    builder(rel, line, &message, opts)
}

fn builder<A>(rel: &str, line: u32, message: &str, opts: &Policy<A>) -> RuleFinding {
    finding(
        rel,
        line.max(1) as usize,
        message,
        opts.shapes.unanalyzable_target(),
    )
}
