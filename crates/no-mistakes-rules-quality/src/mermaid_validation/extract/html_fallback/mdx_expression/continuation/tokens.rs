use super::super::LeadingContinuation;
use no_mistakes_ts_facts::ast::{Token, TokenKind};

pub(super) fn classify_token(
    token: &Token,
    prefixed: &str,
    pending_conditional: bool,
) -> LeadingContinuation {
    use TokenKind as K;
    match token.kind() {
        K::NoSubstitutionTemplate | K::TemplateHead => {
            if prefixed[token.start() as usize..].starts_with("```") {
                LeadingContinuation::End
            } else {
                LeadingContinuation::Continue
            }
        }
        K::Colon if pending_conditional => LeadingContinuation::Continue,
        K::Dot
        | K::QuestionDot
        | K::LParen
        | K::LBrack
        | K::Question
        | K::Question2
        | K::Question2Eq
        | K::Comma
        | K::Plus
        | K::PlusEq
        | K::Minus
        | K::MinusEq
        | K::Star
        | K::StarEq
        | K::Star2
        | K::Star2Eq
        | K::Slash
        | K::SlashEq
        | K::Percent
        | K::PercentEq
        | K::Amp
        | K::Amp2
        | K::AmpEq
        | K::Amp2Eq
        | K::Pipe
        | K::Pipe2
        | K::PipeEq
        | K::Pipe2Eq
        | K::Caret
        | K::CaretEq
        | K::LAngle
        | K::LtEq
        | K::ShiftLeft
        | K::ShiftLeftEq
        | K::RAngle
        | K::GtEq
        | K::ShiftRight
        | K::ShiftRightEq
        | K::ShiftRight3
        | K::ShiftRight3Eq
        | K::Eq
        | K::Eq2
        | K::Eq3
        | K::Neq
        | K::Neq2
        | K::In
        | K::Instanceof
        | K::Extends => LeadingContinuation::Continue,
        _ => LeadingContinuation::End,
    }
}
