//! Pipeline stages that pass standard input through unchanged.

use super::super::nested::executable;
use super::super::Text;
use super::words;
use tree_sitter::Node;

pub(super) fn transparent(source: &Text, stage: Node<'_>) -> bool {
    if stage.kind() != "command" {
        return false;
    }
    let words = words(source, stage);
    let Some(index) = executable(&words, 0) else {
        return false;
    };
    let Some(word) = words.get(index) else {
        return false;
    };
    match word.base_name() {
        "tee" => true,
        "cat" => {
            let mut operands = words[index + 1..].iter();
            if operands.next().is_none() {
                return true;
            }
            let mut operands = words[index + 1..]
                .iter()
                .skip_while(|word| word.text() == "--");
            let first = operands.next();
            first.is_some_and(|word| word.text() == "-") && operands.next().is_none()
        }
        _ => false,
    }
}
