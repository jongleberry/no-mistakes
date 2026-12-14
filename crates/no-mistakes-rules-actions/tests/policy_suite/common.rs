use no_mistakes_rule_kernel::{
    file_diagnostics::Unanalyzable,
    finding::RuleFinding,
    suppression::{
        suppress_domain_findings_with_sources, suppress_rule_findings_with_sources,
        DisableDirective, SuppressedFinding, SuppressionIndex, SuppressionSources,
        SuppressionTarget,
    },
};
use serde::de::DeserializeOwned;
use serde_yaml::Value;
use std::path::{Path, PathBuf};

pub(crate) fn rule_dir(rule_id: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rule_id)
}

pub(crate) fn rule_fixture_root(rule_id: &str) -> PathBuf {
    rule_dir(rule_id).join("fixture")
}

pub(crate) struct YamlDirectiveIndex {
    source: String,
}

impl YamlDirectiveIndex {
    pub(crate) fn new(source: String) -> Self {
        Self { source }
    }
}

fn comment_after_hash(line: &str) -> Option<&str> {
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else {
            match ch {
                '"' => in_double = true,
                '\'' => in_single = true,
                '#' => return Some(line[idx + 1..].trim()),
                _ => {}
            }
        }
    }
    None
}

fn rule_part_matches(part: &str, rule_id: &str) -> bool {
    let head = part
        .split_once("--")
        .map_or(part, |(before, _)| before)
        .split_once(':')
        .map_or_else(
            || part.split_once("--").map_or(part, |(before, _)| before),
            |(before, _)| before,
        )
        .trim();
    if head.is_empty() {
        return true;
    }
    head.split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|token| !token.is_empty())
        .any(|token| token == rule_id || token == "*")
}

impl SuppressionIndex for YamlDirectiveIndex {
    fn matching(&self, rule: &str, line: Option<u32>, _: bool) -> Option<DisableDirective> {
        let trimmed = self.source.trim_start_matches('\u{feff}');
        for (idx, text) in trimmed.lines().enumerate() {
            let dir_line = (idx + 1) as u32;
            let trimmed_line = text.trim_start();
            if let Some(body) = trimmed_line.strip_prefix('#').map(str::trim) {
                if let Some(rest) = body.strip_prefix("no-mistakes-disable-file") {
                    if (rest.is_empty()
                        || rest.starts_with(|c: char| c.is_whitespace() || c == ':' || c == '-'))
                        && rule_part_matches(rest.trim(), rule)
                    {
                        return Some(DisableDirective::File { line: dir_line });
                    }
                }
            }
        }
        let target_line = line?;
        if target_line == 0 {
            return None;
        }
        if target_line > 1 {
            if let Some(prev) = trimmed.lines().nth((target_line - 2) as usize) {
                if let Some(body) = prev.trim_start().strip_prefix('#').map(str::trim) {
                    if let Some(rest) = body.strip_prefix("no-mistakes-disable-next-line") {
                        if (rest.is_empty()
                            || rest
                                .starts_with(|c: char| c.is_whitespace() || c == ':' || c == '-'))
                            && rule_part_matches(rest.trim(), rule)
                        {
                            return Some(DisableDirective::NextLine {
                                line: target_line - 1,
                            });
                        }
                    }
                }
            }
        }
        if let Some(curr) = trimmed.lines().nth((target_line - 1) as usize) {
            if let Some(body) = comment_after_hash(curr) {
                if let Some(rest) = body.strip_prefix("no-mistakes-disable-line") {
                    if (rest.is_empty()
                        || rest.starts_with(|c: char| c.is_whitespace() || c == ':' || c == '-'))
                        && rule_part_matches(rest.trim(), rule)
                    {
                        return Some(DisableDirective::Line { line: target_line });
                    }
                }
            }
        }
        None
    }
}

pub(crate) struct YamlDiskSources;

impl SuppressionSources for YamlDiskSources {
    type Index = YamlDirectiveIndex;
    const ALLOW_ABSOLUTE_PATHS: bool = true;

    fn load_index(&self, root: &Path, candidate: &Path, is_absolute: bool) -> Option<Self::Index> {
        let path = if is_absolute {
            candidate.to_path_buf()
        } else {
            root.join(candidate)
        };
        let source = std::fs::read_to_string(path).ok()?;
        Some(YamlDirectiveIndex::new(source))
    }
}

pub(crate) fn classify_suppression(
    root: &Path,
    finding: &RuleFinding,
    advisory: bool,
) -> Option<SuppressedFinding> {
    let mut candidate = vec![finding];
    let mut suppressed =
        suppress_domain_findings_with_sources(root, &mut candidate, &YamlDiskSources, |item| {
            SuppressionTarget {
                domain: "filesystem",
                rule: &item.rule,
                file: &item.file,
                line: Some(item.line),
                reason: &item.message,
                identity: None,
            }
        });
    suppressed.pop().map(|mut record| {
        record.native_advisory = advisory;
        record
    })
}

pub(crate) fn suppress_findings(root: &Path, findings: &mut Vec<RuleFinding>) {
    suppress_rule_findings_with_sources(root, findings, &YamlDiskSources);
}

pub(crate) fn sort_findings(findings: &mut [RuleFinding]) {
    findings.sort_by(|a, b| {
        (&a.file, a.line, &a.rule, &a.target, &a.message)
            .cmp(&(&b.file, b.line, &b.rule, &b.target, &b.message))
    });
}

pub(crate) fn parse_rule_config_with_default<O: DeserializeOwned + Default>(
    yaml: &str,
    rule_id: &str,
    default_unanalyzable: Unanalyzable,
) -> (O, Option<String>, Unanalyzable) {
    let root: Value = serde_yaml::from_str(yaml).unwrap();
    let default_policy = root
        .get("unanalyzable")
        .and_then(|v| serde_yaml::from_value::<Unanalyzable>(v.clone()).ok())
        .unwrap_or(default_unanalyzable);
    let rule = root
        .get("rules")
        .and_then(Value::as_sequence)
        .and_then(|rules| {
            rules
                .iter()
                .find(|entry| entry.get("rule").and_then(Value::as_str) == Some(rule_id))
        })
        .expect("rule application in config");
    let message = rule
        .get("message")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut opts_val = rule
        .get("options")
        .cloned()
        .unwrap_or_else(|| Value::Mapping(serde_yaml::Mapping::new()));
    let mut policy = default_policy;
    if let Some(map) = opts_val.as_mapping_mut() {
        if let Some(raw_policy) = map.remove(Value::String("unanalyzable".into())) {
            policy = serde_yaml::from_value(raw_policy).unwrap();
        }
        map.remove(Value::String("effort".into()));
    }
    let options: O = if opts_val.is_null() {
        O::default()
    } else {
        serde_yaml::from_value(opts_val).unwrap()
    };
    (options, message, policy)
}

pub(crate) fn parse_rule_config<O: DeserializeOwned + Default>(
    yaml: &str,
    rule_id: &str,
) -> (O, Option<String>, Unanalyzable) {
    parse_rule_config_with_default(yaml, rule_id, Unanalyzable::Report)
}

pub(crate) fn load_rule_config_with_default<O: DeserializeOwned + Default>(
    path: &Path,
    rule_id: &str,
    default_unanalyzable: Unanalyzable,
) -> (O, Option<String>, Unanalyzable) {
    let yaml = std::fs::read_to_string(path).unwrap();
    parse_rule_config_with_default(&yaml, rule_id, default_unanalyzable)
}

pub(crate) fn load_rule_config<O: DeserializeOwned + Default>(
    path: &Path,
    rule_id: &str,
) -> (O, Option<String>, Unanalyzable) {
    load_rule_config_with_default(path, rule_id, Unanalyzable::Report)
}

pub(crate) fn walk_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n == ".git" || n == "node_modules")
                {
                    continue;
                }
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

pub(crate) fn rel_slash(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}
