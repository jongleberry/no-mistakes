use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

/// Parenthesis depth of one piece read alone: the lowest depth it reaches and
/// the depth it ends at. Text the tokenizer rejects reports an unbounded dip,
/// so no CTE scope is assumed to survive it.
#[derive(Clone, Copy)]
pub(super) struct PieceDepth {
    min: i64,
    end: i64,
}

impl PieceDepth {
    pub(super) fn of(sql: &str) -> Self {
        let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() else {
            return Self {
                min: i64::MIN / 2,
                end: 0,
            };
        };
        let (mut depth, mut min) = (0i64, 0i64);
        for token in &tokens {
            match token {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    min = min.min(depth);
                }
                _ => {}
            }
        }
        Self { min, end: depth }
    }
}

/// Whether a CTE declared at the top level of piece `from` is still in scope
/// when piece `to` starts: its scope ends when the `)` that closes the derived
/// table or subquery holding its `WITH` arrives.
pub(super) fn cte_reaches(depths: &[PieceDepth], from: usize, to: usize) -> bool {
    let Some(declaring) = depths.get(from) else {
        return false;
    };
    if declaring.min < 0 {
        return false;
    }
    let mut open = declaring.end;
    for piece in depths.get(from + 1..to).unwrap_or_default() {
        if open + piece.min < 0 {
            return false;
        }
        open += piece.end;
    }
    true
}
