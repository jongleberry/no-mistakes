use super::{Options, Path, PathBuf, Result, RuleFinding, RULE_ID};
use no_mistakes_core::codebase::rules::sort_findings;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::invocation::command_output;
use std::collections::BTreeMap;
use std::process::Command;

pub(crate) fn run_shellcheck(
    root: &Path,
    opts: &Options,
    shell_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let severity = opts.shellcheck.severity.as_str();
    let mut command = Command::new("shellcheck");
    command
        .args(["-f", "gcc", "-S", severity, "--"])
        .args(shell_files);
    let result = command_output(&mut command);
    handle_shellcheck_result(root, shell_files, result)
}

pub(crate) fn handle_shellcheck_result(
    root: &Path,
    shell_files: &[PathBuf],
    result: std::io::Result<std::process::Output>,
) -> Result<Vec<RuleFinding>> {
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(incomplete(
            root,
            shell_files,
            "ShellCheck executable was not found; install shellcheck and make it available on PATH",
        )),
        Err(e) => Err(anyhow::anyhow!("failed to run shellcheck: {e}")),
        Ok(output) if output.status.success() => Ok(Vec::new()),
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut findings: Vec<RuleFinding> = parse_issues(&stdout, shell_files)
                .iter()
                .map(|(path, issues)| issues_finding(root, path, issues))
                .collect();
            // Exit 1 with GCC findings is ShellCheck's normal issues-found result.
            // Other failures do not establish that unreported scripts were checked.
            if findings.is_empty() || output.status.code() != Some(1) {
                let affected: std::collections::HashSet<_> = findings
                    .iter()
                    .map(|finding| finding.file.as_str())
                    .collect();
                let incomplete_files: Vec<_> = shell_files
                    .iter()
                    .filter(|path| !affected.contains(relative_slash_path(root, path).as_str()))
                    .cloned()
                    .collect();
                findings.extend(incomplete(root, &incomplete_files,
                    "ShellCheck did not complete with recognized diagnostics; run shellcheck manually and fix its execution before retrying"));
            }
            sort_findings::sort_by_file(&mut findings);
            Ok(findings)
        }
    }
}

/// A long list costs the reader more than running ShellCheck again.
const MAX_SHOWN_ISSUES: usize = 10;

/// One finding for each file, on line 1, so that a suppression covers the whole script.
fn issues_finding(root: &Path, path: &Path, issues: &[String]) -> RuleFinding {
    let noun = if issues.len() == 1 { "issue" } else { "issues" };
    let shown = &issues[..issues.len().min(MAX_SHOWN_ISSUES)];
    let mut details = format!(
        "shellcheck found {} {noun}: {}",
        issues.len(),
        shown.join("; ")
    );
    if shown.len() < issues.len() {
        details.push_str("; run shellcheck on the file for the rest");
    }
    make_finding(root, path, &details)
}

fn make_finding(root: &Path, path: &Path, details: &str) -> RuleFinding {
    let rel = relative_slash_path(root, path);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        message: format!("{rel}: {details}"),
        file: rel,
        line: 1,
        import: None,
        target: None,
    }
}

static GCC_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

/// The problems of each script, as `line 3 SC2034 (warning) unused appears unused.`
pub(crate) fn parse_issues(
    stdout: &str,
    shell_files: &[PathBuf],
) -> BTreeMap<PathBuf, Vec<String>> {
    let re = GCC_RE.get_or_init(|| {
        regex::Regex::new(r"^(.+):(\d+):\d+: ([a-z]+): (.*?)(?: \[(SC\d+)\])?$")
            .expect("failed to compile GCC_RE regex")
    });
    let shell_set: std::collections::HashSet<&PathBuf> = shell_files.iter().collect();
    let mut issues = BTreeMap::<PathBuf, Vec<String>>::new();
    for captures in stdout.lines().filter_map(|line| re.captures(line)) {
        let path = PathBuf::from(&captures[1]);
        if !shell_set.contains(&path) {
            continue;
        }
        let code = captures
            .get(5)
            .map_or_else(String::new, |code| format!(" {}", code.as_str()));
        issues.entry(path).or_default().push(format!(
            "line {}{code} ({}) {}",
            &captures[2],
            &captures[3],
            captures[4].trim()
        ));
    }
    issues
}

fn incomplete(root: &Path, paths: &[PathBuf], reason: &str) -> Vec<RuleFinding> {
    paths.iter().map(|path| {
        let mut finding = make_finding(root, path, &format!("shellcheck analysis is incomplete: {reason}. This check requires ShellCheck to validate selected shell scripts."));
        finding.target = Some("unanalyzable".into());
        finding
    }).collect()
}
