use crate::codebase::yaml_document::Document;

// A direct `with:` key is the input. A key nested under `<<` is not.
pub(super) fn input_line(source: &str, job_id: &str, index: usize, key: &str) -> usize {
    if let Some(line) = step_with_input_line(source, job_id, index, key) {
        return line;
    }
    super::super::github_actions_workflow_files::step_lines::first_key_line(
        source,
        job_id,
        index,
        &["uses"],
    )
}

pub(super) fn job_input_line(source: &str, job_id: &str, key: &str) -> usize {
    if let Some(doc) = Document::parse(source) {
        if let Some(job_val) = doc
            .roots()
            .first()
            .and_then(|&root| doc.field(root, "jobs"))
            .and_then(|jobs| doc.field(jobs, job_id))
        {
            if !doc.is_alias(job_val) {
                if let Some(line) = direct_with_key(&doc, job_val, key) {
                    return line;
                }
                if let Some(line) = doc.field_line(job_val, "uses") {
                    return line;
                }
            }
        }
    }
    super::super::github_actions_workflow_files::step_lines::job_key_line(source, job_id, &["uses"])
}

fn step_with_input_line(source: &str, job_id: &str, index: usize, key: &str) -> Option<usize> {
    let doc = Document::parse(source)?;
    let &root = doc.roots().first()?;
    let steps_node = if job_id == "(composite)" {
        doc.field(root, "runs")
            .filter(|&runs| !doc.is_alias(runs))
            .and_then(|runs| doc.field(runs, "steps"))?
    } else {
        let jobs = doc.field(root, "jobs")?;
        let (job_key, job) = doc.field_pair(jobs, job_id)?;
        if doc.is_alias(job) {
            return doc.node_line(job_key);
        }
        doc.field(job, "steps")?
    };
    if doc.is_alias(steps_node) {
        return None;
    }
    let &step = doc.sequence(steps_node)?.get(index)?;
    if doc.is_alias(step) {
        return None;
    }
    direct_with_key(&doc, step, key)
}

fn direct_with_key(doc: &Document, parent: usize, key: &str) -> Option<usize> {
    let with_val = doc.field(parent, "with")?;
    if doc.is_alias(with_val) || doc.resolved(with_val).flow {
        return None;
    }
    doc.field_line(with_val, key)
}
