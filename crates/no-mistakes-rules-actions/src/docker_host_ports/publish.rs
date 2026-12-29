use super::flags::{basename, long_arg, short_kind};
use super::mapping::{classify, Verdict};
use super::shell::{commands, Word};

pub(super) struct Hit {
    pub(super) spec: String,
    pub(super) host: String,
    pub(super) line: usize,
}

pub(super) struct UnanalyzableHit {
    pub(super) token: String,
    pub(super) detail: String,
    pub(super) line: usize,
}

pub(super) mod lead;
pub(super) mod wrappers;

pub(super) fn publish_hits(script: &str) -> Vec<Hit> {
    publish_scan(script).0
}

pub(super) fn publish_scan(script: &str) -> (Vec<Hit>, Vec<UnanalyzableHit>) {
    scan(script, false)
}

pub(super) fn scan(script: &str, workspace_user: bool) -> (Vec<Hit>, Vec<UnanalyzableHit>) {
    let (mut hits, mut unknown) = (Vec::new(), Vec::new());
    for command in commands(script) {
        if command.dynamic {
            continue;
        }
        let (cmd_hits, cmd_unknown) = command_hits(&command.words, workspace_user);
        hits.extend(cmd_hits);
        unknown.extend(cmd_unknown);
    }
    (hits, unknown)
}

fn command_hits(words: &[Word], workspace_user: bool) -> (Vec<Hit>, Vec<UnanalyzableHit>) {
    let index = match lead::skip_prefix(words) {
        lead::PrefixResult::NoCommand => return (Vec::new(), Vec::new()),
        lead::PrefixResult::Unread {
            wrapper,
            token,
            line,
            token_index,
        } if lead::unread_hides_target(words, token_index, wrapper, token, false) => {
            let detail = format!(
                "uses unread `{wrapper}` wrapper option `{token}`, so published host ports cannot be checked. Write literal wrapper options or invoke Docker directly."
            );
            return (
                Vec::new(),
                vec![UnanalyzableHit {
                    token: token.to_owned(),
                    detail,
                    line,
                }],
            );
        }
        lead::PrefixResult::Unread { .. } => return (Vec::new(), Vec::new()),
        lead::PrefixResult::Command { index, .. } => index,
    };
    if let Some(operand) = wrappers::raw_shell_operand(words, index) {
        let base = operand.line.saturating_sub(1);
        let (mut hits, mut unknown) = if operand.dynamic {
            (Vec::new(), Vec::new())
        } else {
            scan(&wrappers::script(words, index, operand), workspace_user)
        };
        hits.iter_mut().for_each(|h| h.line += base);
        unknown.iter_mut().for_each(|u| u.line += base);
        // Workspace analysis already reports dynamic shell commands.
        if !workspace_user {
            unknown.extend(wrappers::matrix_script(words, index, operand));
        }
        return (hits, unknown);
    }
    (docker_hits(words, index).unwrap_or_default(), Vec::new())
}

fn docker_hits(words: &[Word], mut index: usize) -> Option<Vec<Hit>> {
    let engine = basename(lead::command_text(words.get(index)?.text.as_str()));
    if !matches!(engine, "docker" | "podman" | "nerdctl") {
        return Some(Vec::new());
    }
    index = lead::skip_globals(words, index + 1);
    if words.get(index).map(|w| w.text.as_str()) == Some("container") {
        index += 1;
    }
    if !matches!(
        words.get(index).map(|w| w.text.as_str()),
        Some("run" | "create")
    ) {
        return Some(Vec::new());
    }
    index += 1;
    let mut hits = Vec::new();
    while index < words.len() {
        let word = &words[index];
        if word.dynamic || word.text == "--" || !word.text.starts_with('-') {
            break;
        }
        let taken =
            if let Some(cluster) = word.text.strip_prefix('-').filter(|t| !t.starts_with('-')) {
                let Some(t) = take_short(cluster, words, index) else {
                    break;
                };
                t
            } else {
                let Some(t) = take_long(word, words, index) else {
                    if word.text.contains('=') {
                        index += 1;
                        continue;
                    }
                    break;
                };
                t
            };
        if let Some(spec) = taken.publish {
            if let Verdict::Literal(host) = classify(&spec) {
                hits.push(Hit {
                    spec,
                    host,
                    line: taken.line,
                });
            }
        }
        index += taken.words;
    }
    Some(hits)
}

struct Taken {
    words: usize,
    publish: Option<String>,
    line: usize,
}

fn take_short(cluster: &str, words: &[Word], index: usize) -> Option<Taken> {
    let chars: Vec<char> = cluster.chars().collect();
    for (pos, &ch) in chars.iter().enumerate() {
        if !short_kind(ch)? {
            continue;
        }
        let rest: String = chars[pos + 1..].iter().collect();
        if rest.is_empty() {
            let next = words.get(index + 1)?;
            let publish = (!next.dynamic && ch == 'p').then(|| next.text.clone());
            return Some(Taken {
                words: 2,
                publish,
                line: next.line,
            });
        }
        let spec = rest.strip_prefix('=').unwrap_or(&rest);
        return Some(Taken {
            words: 1,
            publish: (ch == 'p').then(|| spec.to_owned()),
            line: words[index].line,
        });
    }
    Some(Taken {
        words: 1,
        publish: None,
        line: 0,
    })
}

fn take_long(word: &Word, words: &[Word], index: usize) -> Option<Taken> {
    let body = word.text.strip_prefix("--")?;
    let (name, inline) = body
        .split_once('=')
        .map_or((body, None), |(n, v)| (n, Some(v)));
    if !long_arg(name)? {
        return inline.is_none().then_some(Taken {
            words: 1,
            publish: None,
            line: 0,
        });
    }
    if let Some(value) = inline {
        return Some(Taken {
            words: 1,
            publish: (name == "publish").then(|| value.to_owned()),
            line: word.line,
        });
    }
    let next = words.get(index + 1)?;
    let publish = (!next.dynamic && name == "publish").then(|| next.text.clone());
    Some(Taken {
        words: 2,
        publish,
        line: next.line,
    })
}
