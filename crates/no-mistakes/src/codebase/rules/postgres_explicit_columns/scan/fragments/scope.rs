use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

/// Parenthesis depth of one piece read alone: the lowest depth it reaches and
/// the depth it ends at. Text the tokenizer rejects reports an unbounded dip,
/// so no CTE scope is assumed to survive it. A statement terminator ends every
/// CTE declared before it.
#[derive(Clone, Copy)]
pub(super) struct PieceDepth {
    min: i64,
    end: i64,
    terminates: bool,
    ends_terminated: bool,
}

impl PieceDepth {
    /// A piece the analysis could not recover may close any scope.
    pub(super) fn unknown() -> Self {
        Self {
            min: i64::MIN / 2,
            end: 0,
            terminates: true,
            ends_terminated: true,
        }
    }

    pub(super) fn of(sql: &str) -> Self {
        let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() else {
            return Self {
                min: i64::MIN / 2,
                end: 0,
                terminates: true,
                ends_terminated: true,
            };
        };
        let (mut depth, mut min) = (0i64, 0i64);
        let (mut terminates, mut ends_terminated) = (false, false);
        for token in &tokens {
            if !matches!(token, Token::Whitespace(_)) {
                ends_terminated = matches!(token, Token::SemiColon);
                terminates |= ends_terminated;
            }
            match token {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    min = min.min(depth);
                }
                _ => {}
            }
        }
        Self {
            min,
            end: depth,
            terminates,
            ends_terminated,
        }
    }
}

/// Whether a CTE declared at the top level of piece `from` is still in scope
/// when piece `to` starts: its scope ends when the `)` that closes the derived
/// table or subquery holding its `WITH` arrives. `head` is the part of piece
/// `to` up to the star's line, since the `)` can sit in the star's own piece.
pub(super) fn cte_reaches(depths: &[PieceDepth], from: usize, to: usize, head: PieceDepth) -> bool {
    let Some(declaring) = depths.get(from) else {
        return false;
    };
    if declaring.min < 0 || declaring.ends_terminated {
        return false;
    }
    let mut open = declaring.end;
    for piece in depths.get(from + 1..to).unwrap_or_default() {
        if piece.terminates || open + piece.min < 0 {
            return false;
        }
        open += piece.end;
    }
    !head.terminates && open + head.min >= 0
}
