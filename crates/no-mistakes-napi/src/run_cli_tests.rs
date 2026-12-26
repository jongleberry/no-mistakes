use crate::run_cli::RunCliTask;
use napi::Task;

#[test]
fn run_cli_task_runs_cli_arguments_and_returns_exit_code() {
    let _task = crate::run_cli(vec!["no-mistakes".into(), "--version".into()], None);
    let mut task = RunCliTask::new(vec!["no-mistakes".into(), "--version".into()], false);
    assert_eq!(task.compute().expect("compute should succeed"), 0);
    let mut owned = RunCliTask::new(vec!["no-mistakes".into(), "--version".into()], true);
    assert_eq!(owned.compute().expect("owned compute should succeed"), 0);
}
