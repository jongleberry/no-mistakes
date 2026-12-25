use crate::download_integrity::words::{self, Parse};
use serde_yaml::Value;
use std::path::{Path, PathBuf};

fn command_words(parsed: &Parse) -> Vec<Vec<String>> {
    parsed
        .commands
        .iter()
        .map(|cmd| cmd.words.iter().map(|w| w.text.clone()).collect())
        .collect()
}

fn substitution_bodies(parsed: &Parse) -> Vec<(usize, String)> {
    parsed
        .substitutions
        .iter()
        .map(|(line, _, body)| (*line, body.clone()))
        .collect()
}

fn collect_yaml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_yaml_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("yml") {
            out.push(path);
        }
    }
}

fn is_bourne_step(step: &serde_yaml::Mapping, job: &Value, workflow: &Value) -> bool {
    let shell = step
        .get("shell")
        .or_else(|| job.get("defaults")?.get("run")?.get("shell"))
        .or_else(|| workflow.get("defaults")?.get("run")?.get("shell"));
    if let Some(shell) = shell {
        return matches!(
            shell.as_str(),
            Some("bash" | "sh" | "bash {0}" | "bash -e {0}" | "sh {0}" | "sh -e {0}")
        );
    }
    if job.get("container").is_some() {
        return true;
    }
    let Some(runner) = job.get("runs-on").and_then(Value::as_str) else {
        return false;
    };
    let lower = runner.to_ascii_lowercase();
    matches!(lower.as_str(), "linux" | "macos")
        || ((lower.starts_with("ubuntu-") || lower.starts_with("macos-")) && !lower.contains("${{"))
}

#[test]
fn plain_subshell_and_nested_forms_match_expected_commands() {
    let subshell = super::parse_ordered("(cd dist && cargo insta accept)", true, false);
    assert_eq!(
        command_words(&subshell),
        vec![vec!["cd", "dist"], vec!["cargo", "insta", "accept"]]
    );

    let subshell_flag = super::parse_ordered("(cargo insta test --accept)", true, false);
    assert_eq!(
        command_words(&subshell_flag),
        vec![vec!["cargo", "insta", "test", "--accept"]]
    );

    let backtick = super::parse_ordered("echo `cargo insta accept`", true, false);
    assert_eq!(
        command_words(&backtick),
        vec![vec!["echo", "`cargo insta accept`"]]
    );
    assert_eq!(
        substitution_bodies(&backtick),
        vec![(1, "cargo insta accept".to_owned())]
    );

    let heredoc_quoted = super::parse_ordered(
        "cat <<'EOF'\n$(cargo insta test --accept)\nEOF\n",
        true,
        false,
    );
    assert!(
        heredoc_quoted.substitutions.is_empty(),
        "{:?}",
        heredoc_quoted.substitutions
    );

    let heredoc_unquoted = super::parse_ordered(
        "cat <<EOF\n$(cargo insta test --accept)\nEOF\n",
        true,
        false,
    );
    assert_eq!(
        substitution_bodies(&heredoc_unquoted),
        vec![(2, "cargo insta test --accept".to_owned())]
    );

    let heredoc_tabs = super::parse_ordered(
        "cat <<-EOF\n\t$(cargo insta test --accept)\n\tEOF\n",
        true,
        false,
    );
    assert_eq!(
        substitution_bodies(&heredoc_tabs),
        vec![(2, "cargo insta test --accept".to_owned())]
    );

    let escaped = super::parse_ordered(
        r#"sh -c "echo \"$X\" && cargo insta test --accept""#,
        true,
        false,
    );
    let script_word = &escaped.commands[0].words[2];
    assert!(script_word.holds_escaped_quotes());
    assert!(script_word.script_commands_are_written());
    assert_eq!(
        script_word.script(),
        r#"echo "$X" && cargo insta test --accept"#
    );

    let syntax_error = super::parse_ordered("echo \"$(cargo insta accept", true, false);
    assert!(syntax_error.unterminated_substitution);

    let unclosed_expr = super::parse_ordered("echo ${{ vars.UNCLOSED", true, false);
    assert_eq!(
        command_words(&unclosed_expr),
        command_words(&words::parse_ordered("echo ${{ vars.UNCLOSED", true, false))
    );

    let export_sub = super::parse_ordered("export X=$(cargo insta accept)", true, false);
    assert_eq!(
        substitution_bodies(&export_sub),
        vec![(1, "cargo insta accept".to_owned())]
    );

    let export_quoted = super::parse_ordered(r#"export X="$(cargo insta accept)""#, true, false);
    assert_eq!(
        substitution_bodies(&export_quoted),
        vec![(1, "cargo insta accept".to_owned())]
    );

    let case_pat = super::parse_ordered(
        "case \"$MODE\" in $(cargo insta accept)) echo ok ;; esac",
        true,
        false,
    );
    assert_eq!(
        substitution_bodies(&case_pat),
        vec![(1, "cargo insta accept".to_owned())]
    );
}

#[test]
fn saved_no_insta_fixtures_old_vs_new_differences() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-no-insta-snapshot-updates/fixture");
    let mut files = Vec::new();
    collect_yaml_files(&root, &mut files);
    let total_workflows = files.len();
    let mut total_bourne_steps = 0;
    let mut diffs = Vec::new();

    for file in files {
        let rel = file.strip_prefix(&root).unwrap().display().to_string();
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        let Ok(workflow) = serde_yaml::from_str::<Value>(&raw) else {
            continue;
        };
        let Some(jobs) = workflow.get("jobs").and_then(Value::as_mapping) else {
            continue;
        };
        for (job_key, job) in jobs {
            let job_id = job_key.as_str().unwrap_or("?");
            let Some(steps) = job.get("steps").and_then(Value::as_sequence) else {
                continue;
            };
            for (idx, step) in steps.iter().enumerate() {
                let Some(map) = step.as_mapping() else {
                    continue;
                };
                if !is_bourne_step(map, job, &workflow) {
                    continue;
                }
                let Some(script) = map.get("run").and_then(Value::as_str) else {
                    continue;
                };
                total_bourne_steps += 1;
                let old = words::parse_ordered(script, true, false);
                let new = super::parse_ordered(script, true, false);
                let old_cmds = command_words(&old);
                let new_cmds = command_words(&new);
                let old_subs = substitution_bodies(&old);
                let new_subs = substitution_bodies(&new);
                let old_flags = (
                    old.unterminated_heredoc,
                    old.unterminated_quote,
                    old.unterminated_substitution,
                );
                let new_flags = (
                    new.unterminated_heredoc,
                    new.unterminated_quote,
                    new.unterminated_substitution,
                );
                if old_cmds != new_cmds || old_subs != new_subs || old_flags != new_flags {
                    diffs.push(format!("{rel} {job_id} step {}", idx + 1));
                    println!(
                        "DIFF {rel} {job_id} step {}:\n  script: {:?}\n  old_cmds: {:?}\n  new_cmds: {:?}\n  old_subs: {:?}\n  new_subs: {:?}\n  old_flags: {:?}\n  new_flags: {:?}",
                        idx + 1,
                        script,
                        old_cmds,
                        new_cmds,
                        old_subs,
                        new_subs,
                        old_flags,
                        new_flags
                    );
                }
            }
        }
    }
    println!(
        "TOTAL_WORKFLOWS={total_workflows} TOTAL_BOURNE_STEPS={total_bourne_steps} TOTAL_DIFFS={}",
        diffs.len()
    );
    let expected = [
        "command-forms/.github/workflows/bad.yml build step 1",
        "command-forms/.github/workflows/bad.yml build step 2",
        "command-forms/.github/workflows/bad.yml build step 3",
        "command-forms/.github/workflows/bad.yml build step 4",
        "command-forms/.github/workflows/bad.yml build step 5",
        "command-forms/.github/workflows/clean.yml build step 1",
        "command-forms/.github/workflows/clean.yml build step 2",
        "command-forms/.github/workflows/clean.yml build step 3",
        "command-forms/.github/workflows/clean.yml build step 4",
        "command-forms/.github/workflows/clean.yml build step 5",
        "dynamic-commands/.github/workflows/check.yml tools step 1",
        "escaped-quotes/.github/workflows/ci.yml build step 1",
        "ordinary-runs/.github/workflows/check.yml shell step 6",
        "unanalyzable/.github/workflows/run.yml unit step 10",
        "unanalyzable/.github/workflows/run.yml unit step 11",
        "unanalyzable/.github/workflows/run.yml unit step 23",
    ];
    assert_eq!(diffs, expected);
}
