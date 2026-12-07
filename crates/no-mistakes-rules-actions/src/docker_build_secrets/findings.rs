use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

#[must_use]
pub fn unresolved(file: &str, line: usize, target: &str, detail: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: format!("{file}:{line}: cannot verify Docker build secret policy ({detail})."),
        import: None,
        target: Some(target.to_owned()),
    }
}

pub(super) fn finding(file: &str, line: usize, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message,
        import: None,
        target: Some(target.to_owned()),
    }
}

pub(super) fn dockerfile_secret_message(
    file: &str,
    line: usize,
    instruction: &str,
    name: &str,
) -> String {
    format!(
        "{file}:{line}: Dockerfile `{instruction} {name}` exposes `{name}` in image history or layers. Pass build-time secrets with `--secret id={name},env={name}` and mount them via `RUN --mount=type=secret,id={name}` instead of `{instruction}`."
    )
}

pub(super) fn build_args_secret_message(
    file: &str,
    line: usize,
    uses: &str,
    arg_name: &str,
    secret_name: Option<&str>,
) -> String {
    let id = arg_name
        .is_empty()
        .then_some(secret_name)
        .flatten()
        .unwrap_or(arg_name);
    let label = match (arg_name.is_empty(), secret_name) {
        (false, Some(secret)) if secret != arg_name => {
            format!("`{arg_name}` from `secrets.{secret}`")
        }
        (false, _) => format!("`{arg_name}`"),
        (true, Some(secret)) => format!("`secrets.{secret}`"),
        (true, None) => "a `secrets.*` expression".to_owned(),
    };
    let secret_id = if id.is_empty() { "SECRET_ID" } else { id };
    format!(
        "{file}:{line}: `{uses}` `build-args` passes {label} into the Docker build context and image layers. Use `secrets:` on `{uses}` with `RUN --mount=type=secret,id={secret_id}` (or `--secret id={secret_id},env={secret_id}` in CLI builds)."
    )
}

pub(super) fn cli_build_arg_message(
    file: &str,
    line: usize,
    subcommand: &str,
    arg_name: &str,
    secret_name: Option<&str>,
) -> String {
    let id = arg_name
        .is_empty()
        .then_some(secret_name)
        .flatten()
        .unwrap_or(arg_name);
    let secret_id = if id.is_empty() { "SECRET_ID" } else { id };
    let label = if let Some(secret) = secret_name {
        if !arg_name.is_empty() && arg_name != secret {
            format!("`{arg_name}` (`secrets.{secret}`)")
        } else {
            format!("`{secret}`")
        }
    } else if arg_name.is_empty() {
        "a `secrets.*` expression".to_owned()
    } else {
        format!("`{arg_name}`")
    };
    format!(
        "{file}:{line}: `{subcommand}` passes secret {label} via `--build-arg`, which persists in image history or layers. Use `--secret id={secret_id},env={secret_id}` with `RUN --mount=type=secret,id={secret_id}` instead."
    )
}
