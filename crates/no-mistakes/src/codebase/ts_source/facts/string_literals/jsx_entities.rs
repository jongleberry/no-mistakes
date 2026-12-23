//! Character references in JSX attribute strings, which the parser leaves raw.

use oxc_syntax::xml_entities::XML_ENTITIES;

pub(super) fn decode(raw: &str) -> String {
    let mut parts = raw.split('&');
    let mut decoded = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let replaced = part
            .split_once(';')
            .and_then(|(name, rest)| Some((character(name)?, rest)));
        match replaced {
            Some((character, rest)) => {
                decoded.push(character);
                decoded.push_str(rest);
            }
            None => {
                decoded.push('&');
                decoded.push_str(part);
            }
        }
    }
    decoded
}

fn character(name: &str) -> Option<char> {
    let Some(number) = name.strip_prefix('#') else {
        return XML_ENTITIES.get(name).copied();
    };
    let (digits, radix) = number
        .strip_prefix('x')
        .map_or((number, 10), |hex| (hex, 16));
    if !digits.chars().all(|digit| digit.is_digit(radix)) {
        return None;
    }
    let code = u32::from_str_radix(digits, radix).ok()?;
    Some(char::from_u32(code).unwrap_or('\u{fffd}'))
}
