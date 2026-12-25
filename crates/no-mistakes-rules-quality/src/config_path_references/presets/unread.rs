//! Reports a pnpm selector: a missing folder is a finding, and a folder that
//! cannot be told goes to `unread`.
use super::{exists, finding, push_missing, Extracted, Path, Result, RuleFinding, WorkspaceFilter};

pub fn push_filter(
    root: &Path,
    path: &Path,
    rel: &str,
    rel_files: &[String],
    (findings, unread): (&mut Vec<RuleFinding>, &mut Vec<RuleFinding>),
    filter: WorkspaceFilter,
) -> Result<()> {
    let (reference, folder) = match filter {
        WorkspaceFilter::FromRoot(reference) => {
            return push_missing(root, path, rel, rel_files, findings, reference);
        }
        WorkspaceFilter::Dynamic(selector) => {
            let message = format!(
                "{rel}: cannot check the folder in pnpm selector `{selector}`, because it is only known when the command runs. Write the folder out to have it checked."
            );
            unread.push(finding(rel, message, selector));
            return Ok(());
        }
        WorkspaceFilter::Elsewhere { reference, folder } => (reference, folder),
    };
    // pnpm versions differ in which of the two folders a selector starts from.
    if exists(root, path, rel_files, &reference)? {
        return Ok(());
    }
    let place = match folder {
        Some(folder) => {
            let from_folder = Extracted {
                value: format!("{folder}/{}", reference.value),
                field: reference.field.clone(),
                matching: super::PathMatch::from(reference.value.contains(['*', '?', '{'])),
                base_dir: reference.base_dir,
            };
            if exists(root, path, rel_files, &from_folder)? {
                return Ok(());
            }
            format!("starts in `{folder}`, and the folder is neither there nor in")
        }
        None => {
            "starts in a folder that is only known when it runs, and the folder is not in".into()
        }
    };
    let message = format!(
        "{rel}: cannot check pnpm selector `{}` from `{}`: the command {place} the repository root. Run it from the root to have it checked.",
        reference.value, reference.field
    );
    unread.push(finding(rel, message, reference.value));
    Ok(())
}
