use super::super::{
    verify,
    words::{Command, Word},
};

// A redirection-only exec changes stdout for subsequent commands in this script.
pub(super) fn redirects_shell(command: &Command) -> bool {
    command.redirected_output && matches!(command.words.as_slice(), [word] if word.text == "exec")
}

pub(super) fn exclude_sends(
    command: &Command,
    args: &[Word],
    depth: usize,
    redirected: bool,
    candidates: &mut Vec<super::operands::UrlOperand<'_>>,
) {
    if depth == 0
        && !command.pipes_to_next
        && !redirected
        && !command.redirected_output
        && super::options::dynamic_option("curl", args).is_none()
        && !candidates
            .iter()
            .any(|operand| super::super::url::dynamic(operand.text))
    {
        let sent = sent_urls(args, candidates.len());
        candidates.drain(..sent);
    }
}

// An explicit method overrides the method implied by a request body.
// Ambiguous transfers and response destinations stay in the download check.
fn sent_urls(args: &[Word], candidates: usize) -> usize {
    let mut method = None;
    let mut body = false;
    let mut uploads = 0;
    let mut urls = 0;
    let mut words = args.iter().map(|word| word.text.as_str());
    while let Some(token) = words.next() {
        if token == "--" {
            urls += words.count();
            break;
        }
        if token.starts_with("--") {
            let (key, value) = token
                .split_once('=')
                .map_or((token, None), |(k, v)| (k, Some(v)));
            match key {
                "--request" => method = Some(value.or_else(|| words.next()).unwrap_or_default()),
                "--data" | "--data-raw" | "--data-binary" | "--data-ascii" | "--data-urlencode"
                | "--form" | "--form-string" | "--json" | "--upload-file" => {
                    uploads += usize::from(key == "--upload-file");
                    body = true;
                    if value.is_none() {
                        words.next();
                    }
                }
                "--silent"
                | "--show-error"
                | "--fail"
                | "--fail-with-body"
                | "--location"
                | "--insecure"
                | "--compressed"
                | "--verbose"
                | "--include"
                | "--no-progress-meter" => {}
                "--output" => return 0,
                _ if verify::takes_url_slot("curl", key)
                    || matches!(
                        key,
                        "--url"
                            | "--proxy-user"
                            | "--retry"
                            | "--connect-timeout"
                            | "--max-time"
                            | "--retry-delay"
                            | "--cacert"
                    ) =>
                {
                    urls += usize::from(key == "--url");
                    if value.is_none() {
                        words.next();
                    }
                }
                _ => return 0,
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
                        uploads += usize::from(option == 'T');
                        body |= matches!(option, 'd' | 'F' | 'T');
                        break;
                    }
                    's' | 'S' | 'f' | 'L' | 'k' | 'v' | 'i' | 'q' | 'g' | 'N' | '4' | '6' => {}
                    _ => return 0,
                }
            }
        } else {
            urls += 1;
        }
    }
    // Each upload file applies to just one URL. Later URLs can still fetch bytes.
    let sends = method.map_or(body, |name| {
        matches!(name, "POST" | "PUT" | "PATCH" | "DELETE")
    });
    if !sends || (uploads > 0 && urls != candidates) {
        return 0;
    }
    if uploads > 0 {
        uploads.min(urls)
    } else {
        candidates
    }
}
