//! Continuation segments inherit the first E literal's escape state.
pub(crate) fn decode(value: &str) -> Option<String> {
    let mut bytes = Vec::new();
    append(value, &mut bytes, |_, _| {})?;
    String::from_utf8(bytes).ok()
}

pub(crate) fn append(
    value: &str,
    bytes: &mut Vec<u8>,
    mut emit: impl FnMut(usize, usize),
) -> Option<()> {
    let mut chars = value.char_indices().peekable();
    while let Some((at, mut character)) = chars.next() {
        let start = bytes.len();
        if character == '\\' {
            character = chars.next()?.1;
            character = match character {
                'b' => '\u{0008}',
                'f' => '\u{000c}',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'x' => {
                    let digits = take_digits(&mut chars, 16, 2);
                    if !digits.is_empty() {
                        push_byte(bytes, u8::from_str_radix(&digits, 16).unwrap())?;
                        emit(at, 1);
                        continue;
                    }
                    'x'
                }
                'u' | 'U' => unicode_scalar(&mut chars, character)?,
                digit @ '0'..='7' => {
                    let digits = format!("{digit}{}", take_digits(&mut chars, 8, 2));
                    push_byte(
                        bytes,
                        (u16::from_str_radix(&digits, 8).unwrap() & 255) as u8,
                    )?;
                    emit(at, 1);
                    continue;
                }
                other => other,
            };
        }
        if character == '\0' {
            return None;
        }
        bytes.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
        emit(at, bytes.len() - start);
    }
    Some(())
}

fn push_byte(bytes: &mut Vec<u8>, byte: u8) -> Option<()> {
    (byte != 0).then(|| bytes.push(byte))
}

type Characters<'a> = std::iter::Peekable<std::str::CharIndices<'a>>;

fn unicode_scalar(chars: &mut Characters<'_>, prefix: char) -> Option<char> {
    let first = code_point(chars, prefix)?;
    if !(0xd800..=0xdbff).contains(&first) {
        return char::from_u32(first);
    }
    if chars.next()?.1 != '\\' {
        return None;
    }
    let prefix = chars.next()?.1;
    let second = code_point(chars, prefix)?;
    if !(0xdc00..=0xdfff).contains(&second) {
        return None;
    }
    char::from_u32(0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00))
}

fn code_point(chars: &mut Characters<'_>, prefix: char) -> Option<u32> {
    let count = match prefix {
        'u' => 4,
        'U' => 8,
        _ => return None,
    };
    let digits = take_digits(chars, 16, count);
    (digits.len() == count).then(|| u32::from_str_radix(&digits, 16).unwrap())
}

// Callers bound the digit count so numeric conversion cannot overflow.
fn take_digits(chars: &mut Characters<'_>, radix: u32, max: usize) -> String {
    let mut digits = String::new();
    while digits.len() < max && chars.peek().is_some_and(|(_, value)| value.is_digit(radix)) {
        digits.push(chars.next().unwrap().1);
    }
    digits
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2, nm_shard_postgres_source)))]
mod tests;
