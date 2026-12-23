use super::patterns::TaskGlob;
use super::unanalyzable_warning;
use crate::tests::Warning;

const DEFAULT_INPUTS: &str = "$TURBO_DEFAULT$";

/// Files Turbo documents as inputs even when an exclusion names them.
const PACKAGE_CONFIG_INPUTS: [&str; 3] = ["package.json", "turbo.json", "turbo.jsonc"];

/// Resolves a task's inputs to repository globs.
pub(super) fn task_globs(
    raw: &[String],
    project_root: &str,
    extends_inputs: Option<&[String]>,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<TaskGlob> {
    let mut out = Vec::new();
    expand(raw, project_root, extends_inputs, file, warnings, &mut out);
    out
}

/// The package's own configuration files, which no input list can exclude.
pub(super) fn package_config_globs(project_root: &str) -> Vec<TaskGlob> {
    PACKAGE_CONFIG_INPUTS
        .iter()
        .map(|name| TaskGlob::new(false, project_root, name))
        .collect()
}

/// Resolves a `!`-prefixed exclusion or an inclusion written relative to `base`.
pub(super) fn signed_glob(entry: &str, base: &str) -> TaskGlob {
    let (negated, body) = sign(entry);
    TaskGlob::new(negated, base, body)
}

fn sign(entry: &str) -> (bool, &str) {
    let trimmed = entry.trim();
    trimmed
        .strip_prefix('!')
        .map_or((false, trimmed), |rest| (true, rest.trim()))
}

fn expand(
    raw: &[String],
    project_root: &str,
    extends_inputs: Option<&[String]>,
    file: &str,
    warnings: &mut Vec<Warning>,
    out: &mut Vec<TaskGlob>,
) {
    for entry in raw {
        let (negated, body) = sign(entry);
        if body == "$TURBO_EXTENDS$" && !negated {
            let parent = extends_inputs.map(<[String]>::to_vec).unwrap_or_else(|| {
                warnings.push(unanalyzable_warning(
                    file,
                    format!("`$TURBO_EXTENDS$` in `{file}` has no parent task inputs to extend"),
                ));
                vec![DEFAULT_INPUTS.to_string()]
            });
            expand(&parent, project_root, None, file, warnings, out);
        } else if body == DEFAULT_INPUTS {
            // Turbo only reads the unnegated token; `!$TURBO_DEFAULT$` excludes nothing.
            if !negated {
                out.push(TaskGlob::new(false, project_root, "**"));
            }
        } else if let Some(rest) = body.strip_prefix("$TURBO_ROOT$/") {
            out.push(TaskGlob::new(negated, "", rest));
        } else if body == "$TURBO_ROOT$" {
            out.push(TaskGlob::new(negated, "", "**"));
        } else if body.contains("$TURBO_") {
            warnings.push(unanalyzable_warning(
                file,
                format!("unsupported Turbo input token `{entry}` in `{file}`"),
            ));
        } else if body.is_empty() {
            warnings.push(unanalyzable_warning(
                file,
                format!("ignoring blank task input pattern `{entry}`"),
            ));
        } else {
            out.push(TaskGlob::new(negated, project_root, body));
        }
    }
}
