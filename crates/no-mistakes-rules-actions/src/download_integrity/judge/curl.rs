use super::super::{verify, words::Word};

// An explicit method overrides the method implied by a request body.
// Ambiguous transfers and response destinations stay in the download check.
pub(super) fn sends_only(args: &[Word]) -> bool {
    let mut method = None;
    let mut body = false;
    let mut words = args.iter().map(|word| word.text.as_str());
    while let Some(token) = words.next() {
        if token == "--" {
            break;
        }
        if token.starts_with("--") {
            let (key, value) = token
                .split_once('=')
                .map_or((token, None), |(k, v)| (k, Some(v)));
            match key {
                "--output" | "--remote-name" | "--remote-name-all" | "--next" | "--get"
                | "--config" | "--head" => return false,
                "--request" => method = Some(value.or_else(|| words.next()).unwrap_or_default()),
                "--data" | "--data-raw" | "--data-binary" | "--data-ascii" | "--data-urlencode"
                | "--form" | "--form-string" | "--json" | "--upload-file" => {
                    body = true;
                    if value.is_none() {
                        words.next();
                    }
                }
                _ if verify::takes_url_slot("curl", token) || token == "--url" => {
                    words.next();
                }
                _ => {}
            }
        } else if let Some(cluster) = token.strip_prefix('-') {
            for (index, option) in cluster.char_indices() {
                match option {
                    'X' | 'd' | 'F' | 'T' | 'H' | 'A' | 'u' | 'b' | 'e' | 'x' | 'w' => {
                        let tail = &cluster[index + 1..];
                        let value = if tail.is_empty() {
                            words.next().unwrap_or_default()
                        } else {
                            tail
                        };
                        if option == 'X' {
                            method = Some(value);
                        }
                        body |= matches!(option, 'd' | 'F' | 'T');
                        break;
                    }
                    's' | 'S' | 'f' | 'L' | 'k' | 'v' | 'i' | 'q' | 'g' | 'N' | '4' | '6' => {}
                    _ => return false,
                }
            }
        }
    }
    method.map_or(body, |name| {
        matches!(name, "POST" | "PUT" | "PATCH" | "DELETE")
    })
}
