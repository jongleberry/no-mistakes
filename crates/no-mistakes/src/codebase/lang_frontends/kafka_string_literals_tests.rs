use super::{append_escape, append_text, delimited};

#[test]
fn malformed_kafka_literal_pieces_are_rejected() {
    let input = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/kafka-languages/regressions/literal-rejections.txt",
    ));
    for row in input.lines() {
        let (kind, rest) = row.split_once('|').unwrap();
        let (language, piece) = rest.split_once('|').unwrap();
        let dart = language == "dart";
        let mut output = Vec::new();
        let accepted = match kind {
            "escape" => append_escape(&mut output, piece, dart).is_some(),
            "text" => append_text(&mut output, piece).is_some(),
            "delimiter" => delimited(piece, dart).is_some(),
            _ => panic!("unknown fixture kind {kind}"),
        };
        assert!(!accepted, "{language} accepted {kind} {piece:?}");
    }
}
