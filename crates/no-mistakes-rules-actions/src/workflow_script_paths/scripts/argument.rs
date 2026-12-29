use super::paths::{self, unanalyzable};
use super::{ScanState, ScriptHit, WorkingDir};
use crate::workflow_script_paths::extract::ScriptArg;

pub(super) fn check_argument(
    name: &str,
    arg: Option<ScriptArg<'_>>,
    dynamic: bool,
    dir: &WorkingDir,
    state: &ScanState<'_>,
    hits: &mut Vec<ScriptHit>,
) {
    match arg {
        Some(ScriptArg::BunPath(target, cwd, additional, unsupported)) => {
            let base = cwd.map(|(word, raw)| if paths::is_dynamic_word(word, dynamic) || raw.contains(['*', '?', '[']) {
                WorkingDir::Dynamic(raw.to_string())
            } else {
                super::cd::resolve_cd_path(dir, raw)
            });
            for entry in std::iter::once(target).chain(additional) {
                paths::check_candidate(entry, dynamic, base.as_ref().unwrap_or(dir), state.script_dirs, state.all_scripts, state.line_offset, hits);
            }
            if let Some(flag) = unsupported {
                hits.push(unanalyzable(
                    flag.line + state.line_offset,
                    flag.text.clone(),
                    format!("uses unsupported Bun option `{}`, so later build inputs cannot be identified. Put the entrypoints before this option.", flag.text),
                ));
            }
        }
        Some(ScriptArg::Unsupported(flag)) => hits.push(unanalyzable(
            flag.line + state.line_offset,
            flag.text.clone(),
            format!("uses unsupported Bun option `{}`, so the script input cannot be identified. Use a supported option or invoke the script directly.", flag.text),
        )),
        Some(ScriptArg::Path(target)) => paths::check_candidate(
            target,
            dynamic,
            dir,
            state.script_dirs,
            state.all_scripts,
            state.line_offset,
            hits,
        ),
        Some(ScriptArg::DirectoryFlag(flag)) => hits.push(unanalyzable(
            flag.line + state.line_offset,
            flag.text.clone(),
            format!(
                "runs `{name}` with `{}`, which changes the working directory, so the script path cannot be proven {}. Invoke the script from the repository root or a literal working-directory.",
                flag.text,
                paths::proof_target(state.all_scripts)
            ),
        )),
        None => {}
    }
}
