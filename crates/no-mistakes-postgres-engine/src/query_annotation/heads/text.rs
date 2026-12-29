use super::HeadProof;
use oxc_ast::ast::Expression;

/// A literal's EOF proof can change after a builder append: BEGIN may become
/// BEGINNING, and B may become BEGIN. Retain the continuation proof separately.
#[derive(Clone, Copy)]
pub struct TextHead {
    pub tagged: bool,
    pub appended: bool,
    pub opaque: bool,
    pub current: HeadProof,
    pub continued: HeadProof,
}

pub fn head<'a>(
    expression: &'a Expression<'a>,
    continued: bool,
    appended: bool,
    opaque: bool,
) -> Option<TextHead> {
    let (text, tagged, interpolated) = match expression {
        Expression::StringLiteral(value) => {
            (no_mistakes_ts_facts::ast::js_literal(value), false, false)
        }
        Expression::TemplateLiteral(value) => (
            value
                .quasis
                .first()
                .filter(|part| part.value.cooked.is_some())
                .map(no_mistakes_ts_facts::ast::template_quasi_text)?,
            false,
            !value.expressions.is_empty(),
        ),
        Expression::TaggedTemplateExpression(value) => (
            value
                .quasi
                .quasis
                .first()
                .filter(|part| part.value.cooked.is_some())
                .map(no_mistakes_ts_facts::ast::template_quasi_text)?,
            true,
            !value.quasi.expressions.is_empty(),
        ),
        _ => return None,
    };
    let (complete, continued_proof) = classify(&text);
    Some(TextHead {
        tagged: tagged || appended,
        appended,
        opaque,
        current: if continued || interpolated || appended {
            continued_proof
        } else {
            complete
        },
        continued: continued_proof,
    })
}

pub(super) fn classify(text: &str) -> (HeadProof, HeadProof) {
    // Share max's Unicode and multiple-leading-comment transaction semantics.
    use no_mistakes_postgres_sql::annotation::{transaction_command_prefix, TransactionPrefix};
    let transaction = transaction_command_prefix(text);
    let complete = if transaction.is_some() {
        HeadProof::Literal
    } else {
        HeadProof::Missing
    };
    match transaction {
        Some(TransactionPrefix::Bounded) => return (complete, HeadProof::Literal),
        Some(TransactionPrefix::OpenWord) | None => {}
    }
    let mut leading = text.trim_start();
    loop {
        if leading.is_empty() || leading == "/" {
            return (complete, HeadProof::Unproven);
        }
        let Some(comment) = leading.strip_prefix("/*") else {
            break;
        };
        let Some(end) = comment.find("*/") else {
            return (complete, HeadProof::Unproven);
        };
        leading = comment[end + 2..].trim_start();
    }
    if ["BEGIN", "COMMIT", "ROLLBACK"].iter().any(|command| {
        leading.len() <= command.len()
            && command
                .get(..leading.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(leading))
    }) {
        (complete, HeadProof::Unproven)
    } else {
        (complete, HeadProof::Missing)
    }
}

pub fn annotation_prefix(text: &str) -> HeadProof {
    if super::syntax::literals::named(text) {
        HeadProof::Literal
    } else {
        classify(text).1
    }
}
