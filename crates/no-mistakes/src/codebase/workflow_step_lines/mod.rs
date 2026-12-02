use crate::codebase::yaml_document::Document;

mod extract;

#[derive(Debug, Clone)]
pub(crate) struct Field {
    pub name: String,
    pub line: usize,
    pub value_line: usize,
    pub value: String,
    pub block_key: bool,
}

#[derive(Debug)]
pub(crate) struct Step {
    pub line: usize,
    pub fields: Vec<Field>,
    pub inputs: Vec<Field>,
}

#[derive(Debug)]
pub(crate) struct Job {
    pub name: String,
    pub steps: Vec<Step>,
}

pub(crate) fn walk_steps(source: &str, action: bool) -> Vec<Job> {
    extract::walk_steps(source, action)
}

pub(crate) fn first_key_line(source: &str, job_id: &str, index: usize, keys: &[&str]) -> usize {
    lookup_line(source, job_id, index, None, keys)
}

pub(crate) fn first_input_key_line(
    source: &str,
    job_id: &str,
    index: usize,
    input: &str,
    step_keys: &[&str],
) -> usize {
    lookup_line(source, job_id, index, Some(input), step_keys)
}

fn lookup_line(
    source: &str,
    job_id: &str,
    index: usize,
    input: Option<&str>,
    step_keys: &[&str],
) -> usize {
    let Some(job) = walk_steps(source, job_id == "(composite)")
        .into_iter()
        .find(|job| job.name == job_id)
    else {
        return 1;
    };
    let Some(step) = job.steps.get(index) else {
        return 1;
    };
    input
        .and_then(|key| field_line(&step.inputs, key))
        .or_else(|| {
            step_keys
                .iter()
                .find_map(|key| field_line(&step.fields, key))
        })
        .unwrap_or(step.line)
}

fn field_line(fields: &[Field], key: &str) -> Option<usize> {
    fields
        .iter()
        .find(|field| field.block_key && field.name == key)
        .map(|field| field.line)
}

pub(crate) fn job_key_line(source: &str, job_id: &str, keys: &[&str]) -> usize {
    let Some(doc) = Document::parse(source) else {
        return 1;
    };
    let Some(&root) = doc.roots().first() else {
        return 1;
    };
    let Some(jobs_val) = doc.field(root, "jobs") else {
        return 1;
    };
    let Some((job_key, job_val)) = doc.field_pair(jobs_val, job_id) else {
        return 1;
    };
    let job_line = doc.nodes[job_key].line;
    if doc.is_alias(job_val) {
        return job_line;
    }
    keys.iter()
        .find_map(|key| doc.field_line(job_val, key))
        .unwrap_or(job_line)
}

pub(crate) fn yaml_plain(value: &str) -> String {
    let text = value.trim();
    if text.contains('\n') {
        return text.to_string();
    }
    if let Some(inner) = quoted(text, '"') {
        return inner.replace("\\\"", "\"");
    }
    if let Some(inner) = quoted(text, '\'') {
        return inner.replace("''", "'");
    }
    text.split(" #").next().unwrap_or(text).trim().to_string()
}

fn quoted(value: &str, quote: char) -> Option<String> {
    let rest = value.strip_prefix(quote)?;
    let mut chars = rest.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if quote == '"' && ch == '\\' {
            chars.next();
            continue;
        }
        if ch == quote {
            if quote == '\'' && chars.peek().is_some_and(|&(_, next)| next == '\'') {
                chars.next();
                continue;
            }
            let after = rest[idx + quote.len_utf8()..].trim();
            return (after.is_empty() || after.starts_with('#')).then(|| rest[..idx].to_string());
        }
    }
    None
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
