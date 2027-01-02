use super::{identifier, is_boundary, Lexer, Word};

impl<'a> Lexer<'a> {
    pub(super) fn array_elements(&mut self, word: &mut Word<'a>, word_start: usize) -> bool {
        let mut literal = false;
        let mut items: Option<Vec<&'a str>> = Some(Vec::new());
        while let Some(byte) = self.current() {
            if self.continuation() {
                continue;
            }
            match byte {
                b')' => {
                    self.advance();
                    word.array_items = items;
                    return literal;
                }
                b'#' => {
                    let comment_start = self.offset - word_start;
                    self.skip_comment();
                    word.comment_ranges
                        .push(comment_start..(self.offset - word_start));
                }
                byte if byte.is_ascii_whitespace() => self.advance(),
                byte if is_boundary(byte) => {
                    self.skip_group(b')');
                    return literal;
                }
                _ => {
                    let indexed = self.skip_literal_array_index();
                    let item_offset = self.offset - word_start;
                    let item = self.word();
                    literal |= !item.dynamic;
                    let is_copy = item
                        .raw
                        .strip_prefix("\"${")
                        .and_then(|body| body.strip_suffix("[@]}\""))
                        .filter(|name| identifier(name));
                    if let Some(name) = is_copy {
                        word.array_copies.push(name);
                        items = None;
                    } else if item.dynamic {
                        word.array_dynamic = true;
                        items = None;
                    } else if indexed {
                        items = None;
                    } else if let Some(list) = &mut items {
                        if list.len() < 256 {
                            list.push(item.raw);
                        } else {
                            items = None;
                        }
                    }
                    word.refs.extend(item.refs.into_iter().map(|mut r| {
                        r.offset += item_offset;
                        r
                    }));
                }
            }
        }
        literal
    }

    fn skip_literal_array_index(&mut self) -> bool {
        if let Some(index) = self.rest().strip_prefix('[') {
            let suffix = index.trim_start_matches(|ch: char| ch.is_ascii_digit());
            if suffix.len() < index.len() && suffix.starts_with("]=") {
                self.offset += 3 + index.len() - suffix.len();
                return true;
            }
        }
        false
    }
}
