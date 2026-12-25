//! Reports a pnpm selector: a missing folder is a finding, and a folder that
//! cannot be told goes to `unread`.
use super::{
    exists, finding, push_missing, Extracted, KeyLine, Path, Result, RuleFinding, WorkspaceFilter,
};

pub fn push_filter(
    root: &Path,
    path: &Path,
    rel: &str,
    rel_files: &[String],
    (findings, unread, key_line): (&mut Vec<RuleFinding>, &mut Vec<RuleFinding>, KeyLine<'_>),
    filter: WorkspaceFilter,
) -> Result<()> {
    let (reference, folder) = match filter {
        WorkspaceFilter::FromRoot(reference) => {
            return push_missing(root, path, rel, rel_files, (findings, key_line), reference);
        }
        WorkspaceFilter::Dynamic { at, selector } => {
            let line = key_line(&at).unwrap_or(1);
            let message = format!(
                "{rel}: cannot check the folder in pnpm selector `{selector}`, because it is only known when the command runs. Write the folder out to have it checked."
            );
            unread.push(finding(rel, line, message, selector));
            return Ok(());
        }
        WorkspaceFilter::AfterDynamic {
            reference,
            folder,
            before,
        } => {
            if exists_from(root, path, rel_files, &reference, folder.as_deref())? {
                return Ok(());
            }
            let line = key_line(&reference.at).unwrap_or(1);
            let message = format!(
                "{rel}: cannot check pnpm selector `{}` because `{before}` before `--filter` may name a script. Write `{before}` out or move `--filter` ahead of it to have it checked.",
                reference.value
            );
            unread.push(finding(rel, line, message, reference.value));
            return Ok(());
        }
        WorkspaceFilter::Elsewhere { reference, folder } => (reference, folder),
    };
    // pnpm versions differ in which of the two folders a selector starts from.
    if exists_from(root, path, rel_files, &reference, folder.as_deref())? {
        return Ok(());
    }
    let place = match folder {
        Some(folder) => format!("starts in `{folder}`, and the folder is neither there nor in"),
        None => {
            "starts in a folder that is only known when it runs, and the folder is not in".into()
        }
    };
    let line = key_line(&reference.at).unwrap_or(1);
    let label = reference.label.unwrap_or_else(|| reference.at.to_string());
    let message = format!(
        "{rel}: cannot check pnpm selector `{}` from `{label}`: the command {place} the repository root. Run it from the root to have it checked.",
        reference.value
    );
    unread.push(finding(rel, line, message, reference.value));
    Ok(())
}

fn exists_from(
    root: &Path,
    path: &Path,
    rel_files: &[String],
    reference: &Extracted,
    folder: Option<&str>,
) -> Result<bool> {
    if exists(root, path, rel_files, reference)? {
        return Ok(true);
    }
    let Some(folder) = folder.filter(|folder| !folder.is_empty()) else {
        return Ok(false);
    };
    let from_folder = Extracted {
        at: reference.at.clone(),
        label: reference.label.clone(),
        value: format!("{folder}/{}", reference.value),
        matching: super::PathMatch::folder(reference.value.contains(['*', '?', '{'])),
        base_dir: reference.base_dir,
    };
    exists(root, path, rel_files, &from_folder)
}
