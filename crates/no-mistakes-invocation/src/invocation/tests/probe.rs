use super::*;

#[test]
fn probe_output_inherits_the_group_unless_the_deadline_owns_cleanup() {
    use nix::unistd::{getpgrp, Pid};
    let _serial = deadline_test_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for timed in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let log = directory.path().join("identity");
        let mut command = Command::new(fixture_path("msbuild-stall/dotnet"));
        command
            .arg("msbuild")
            .env("MSBUILD_TEST_MODE", "group")
            .env("MSBUILD_TEST_LOG", &log);
        if timed {
            command.arg("stall");
        }
        let _guard = DeadlineGuard::install_for_invocation(
            timed.then_some(Duration::from_secs(3)),
            Some(std::thread::current().id()),
        )
        .unwrap();
        let result = probe_output(&mut command, "dotnet msbuild");
        let identity = std::fs::read_to_string(&log).unwrap();
        let ids: Vec<_> = identity
            .split_whitespace()
            .map(|s| Pid::from_raw(s.parse().unwrap()))
            .collect();
        let [pid, group] = ids[..] else {
            panic!("{identity}")
        };
        if timed {
            assert_eq!(group, pid);
            assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
            assert_eq!(
                nix::sys::signal::killpg(group, None),
                Err(nix::errno::Errno::ESRCH)
            );
        } else {
            assert_eq!(group, getpgrp());
            assert_eq!(result.unwrap().stdout, b"completed");
        }
    }
}
