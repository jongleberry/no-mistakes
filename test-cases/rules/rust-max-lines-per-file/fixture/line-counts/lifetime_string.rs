const HELP: &'static str = "first
// still text
last";
// a comment
/* a block
comment */
const QUOTE: char = '"';
// another comment
const ESCAPED: u8 = b'\'';
// a third comment
const ACCENT: char = 'é';

fn scan() {
    'outer: loop {
        // a fourth comment
        break 'outer;
    }
}
