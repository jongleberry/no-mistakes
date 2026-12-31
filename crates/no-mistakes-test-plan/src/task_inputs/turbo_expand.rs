use super::patterns::{split_entry, TaskGlob, Tool};
use super::unanalyzable_warning;
use no_mistakes_core::tests::Warning;

const DEFAULT_INPUTS: &str = "$TURBO_DEFAULT$";
const EXTENDS_INPUTS: &str = "$TURBO_EXTENDS$";

/// Files Turbo documents as inputs even when an exclusion names them.
pub(super) const PACKAGE_CONFIG_INPUTS: [&str; 3] = ["package.json", "turbo.json", "turbo.jsonc"];

/// A task's input list resolved to repository globs.
#[derive(Default)]
pub(super) struct Expanded {
    pub(super) globs: Vec<TaskGlob>,
    /// The list holds `$TURBO_DEFAULT$`, which changes how Turbo applies exclusions.
    pub(super) default: bool,
}

pub(super) fn expand_inputs(
    raw: &[String],
    project_root: &str,
    extends_inputs: Option<&[String]>,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Expanded {
    let mut out = Expanded::default();
    expand(raw, project_root, extends_inputs, file, warnings, &mut out);
    out
}

fn expand(
    raw: &[String],
    project_root: &str,
    extends_inputs: Option<&[String]>,
    file: &str,
    warnings: &mut Vec<Warning>,
    out: &mut Expanded,
) {
    let turbo = |negated, base: &str, pattern| TaskGlob::new(Tool::Turbo, negated, base, pattern);
    for entry in raw {
        let Some((negated, body)) = split_entry(entry, file, warnings) else {
            continue;
        };
        let under_root = body
            .strip_prefix("$TURBO_ROOT$")
            .and_then(|rest| match rest {
                "" => Some("**"),
                rest => rest.strip_prefix('/'),
            })
            .filter(|rest| !rest.contains("$TURBO_"));
        if body == EXTENDS_INPUTS && !negated {
            let parent = extends_inputs.map(<[String]>::to_vec).unwrap_or_else(|| {
                warnings.push(unanalyzable_warning(
                    file,
                    format!(
                        "`{EXTENDS_INPUTS}` in `{file}` has no parent task inputs to extend; \
                         selecting the package's files"
                    ),
                ));
                vec![DEFAULT_INPUTS.to_string()]
            });
            expand(&parent, project_root, None, file, warnings, out);
        } else if body == DEFAULT_INPUTS && !negated {
            out.default = true;
            out.globs.push(turbo(false, project_root, "**"));
        } else if let Some(rest) = under_root {
            out.globs.push(turbo(negated, "", rest));
        } else if body.contains("$TURBO_") || body.starts_with('/') {
            // Turbo reads only the exact tokens, so nothing says what this names.
            let consequence = if negated {
                "ignoring the exclusion"
            } else {
                out.globs.push(TaskGlob::everything());
                "selecting every file"
            };
            warnings.push(unanalyzable_warning(
                file,
                format!("unsupported Turbo input `{entry}` in `{file}`; {consequence}"),
            ));
        } else {
            out.globs.push(turbo(negated, project_root, body));
        }
    }
}
