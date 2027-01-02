//! A numbered parameter whose number is counted at run time:
//! `id = $${values.push(id)}`.
use super::super::super::super::super::ScopeVisitor;
use super::super::super::super::Recovered;
use crate::embedded::placeholders;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::TemplateLiteral;
use oxc_span::GetSpan;

/// Replaces the `$` before the hole at `index`, and the hole, with one bound
/// value. The number itself is unknown, and inventing one could make two
/// parameters look equal, so the text gets the marker any other bound value has.
pub(super) fn splice(
    visitor: &ScopeVisitor<'_>,
    template: &TemplateLiteral<'_>,
    index: usize,
    versions: &mut [Recovered],
) -> Option<()> {
    let hole = &template.expressions[index];
    if !visitor.arrays.is_number(hole.span()) || !ends_parameter(template, index + 1) {
        return None;
    }
    let start = hole.span().start;
    let line = byte_offset_to_line(visitor.source, start as usize);
    let mut value = Recovered::empty(line);
    value.sql = placeholders::internal_placeholder(1);
    value.lookup.binds = 1;
    value.origins = vec![start; value.sql.len()];
    for version in versions {
        let before = version.sql.strip_suffix('$')?;
        if !starts_parameter(before) {
            return None;
        }
        let length = before.len();
        version.sql.truncate(length);
        version.origins.truncate(length);
        version.append_sql(&value);
    }
    Some(())
}

/// `tbl$1` is a name, `$$1` opens a quoted string, and `'$1'` is text.
fn starts_parameter(before: &str) -> bool {
    !before.ends_with(continues_word)
        && before.matches('\'').count().is_multiple_of(2)
        && before.matches('"').count().is_multiple_of(2)
}

/// Whether the text after the number leaves it whole. A second hole right
/// after it could add digits.
fn ends_parameter(template: &TemplateLiteral<'_>, next: usize) -> bool {
    let after = crate::embedded::tags::quasi_text(&template.quasis[next], false);
    if after.is_empty() {
        return next == template.expressions.len();
    }
    !after.starts_with(continues_word)
}

fn continues_word(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '$') || !character.is_ascii()
}
