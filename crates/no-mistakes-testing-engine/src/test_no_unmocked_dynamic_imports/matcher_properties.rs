use anyhow::Result;
use regex::Regex;
mod property_strings;
mod regex_literals;

pub use property_strings::extract_property_strings;
use regex_literals::extract_test_regex_literals;

pub fn extract_test_regexes(source: &str) -> Vec<String> {
    let mut regexes = extract_property_strings(source, "testRegex");
    regexes.extend(extract_test_regex_literals(source));
    regexes
}

pub fn build_regexes(patterns: &[String]) -> Result<Vec<Regex>> {
    let mut regexes = Vec::new();
    for pattern in patterns {
        regexes.push(Regex::new(pattern)?);
    }
    Ok(regexes)
}

pub fn extract_test_property_strings(source: &str, property: &str) -> Vec<String> {
    find_property_object(source, "test")
        .map(|test| extract_property_strings(test, property))
        .unwrap_or_default()
}

fn find_property_object<'a>(source: &'a str, property: &str) -> Option<&'a str> {
    let re = Regex::new(&format!(r#"\b{}\s*:\s*\{{"#, regex::escape(property)))
        .expect("object property regex compiles");
    let mat = re.find(source)?;
    let open = source[mat.start()..].find('{')? + mat.start();
    let close = matching_brace(source, open)?;
    source.get(open + 1..close)
}

fn matching_brace(source: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (idx, ch) in source.char_indices().skip_while(|(idx, _)| *idx < open) {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' | '`' => quote = Some(ch),
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;
