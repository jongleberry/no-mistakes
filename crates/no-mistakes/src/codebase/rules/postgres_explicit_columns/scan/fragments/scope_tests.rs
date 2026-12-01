use super::scope::{cte_reaches, PieceDepth};

fn reaches(pieces: &[&str], from: usize, to: usize) -> bool {
    let depths: Vec<PieceDepth> = pieces.iter().map(|sql| PieceDepth::of(sql)).collect();
    cte_reaches(&depths, from, to)
}

#[test]
fn trailing_semicolon_ends_the_declaring_pieces_cte_scope() {
    let declaring = "WITH users AS (SELECT id FROM users) SELECT id FROM users;";
    assert!(!reaches(&[declaring, "SELECT * FROM users"], 0, 1));
    assert!(!reaches(&[&format!("{declaring}  -- done\n"), "SELECT 1"], 0, 1));
}

#[test]
fn semicolon_in_a_middle_piece_ends_the_scope() {
    let declaring = "WITH users AS (SELECT id FROM users) SELECT id FROM users";
    assert!(!reaches(&[declaring, " ORDER BY id; ", "SELECT * FROM users"], 0, 2));
}

#[test]
fn scope_survives_pieces_without_a_terminator() {
    let declaring = "WITH users AS (SELECT id FROM users) SELECT id FROM (";
    assert!(reaches(&[declaring, "SELECT 1", "SELECT * FROM users"], 0, 2));
}
