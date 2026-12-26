use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/node-api/option-effects/fixture");
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .expect("no-mistakes should run")
}

fn report(args: &[&str]) -> Value {
    let output = run(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn has(report: &Value, text: &str) -> bool {
    report.to_string().contains(text)
}

#[test]
fn queue_queries_read_the_selected_config() {
    for args in [
        vec!["queues", "edges"],
        vec!["queues", "related", "api/queue.ts"],
    ] {
        let default = report(&args);
        let selected = report(&[args.as_slice(), &["--config", "explicit.yml"]].concat());
        // `explicit.yml` declares the wrapper that enqueues the receipt job.
        for (result, wrapper) in [(&default, false), (&selected, true)] {
            assert!(has(result, "api/queue.ts#welcome"), "{args:?}: {result}");
            assert_eq!(
                has(result, "api/queue.ts#receipt"),
                wrapper,
                "{args:?}: {result}"
            );
        }
    }
}

#[test]
fn server_queries_read_the_selected_config() {
    for args in [
        vec!["server", "routes"],
        vec!["server", "edges"],
        vec!["server", "related", "admin/server.ts"],
        vec!["server", "contracts"],
    ] {
        let default = report(&args);
        let selected = report(&[args.as_slice(), &["--config", "explicit.yml"]].concat());
        assert!(has(&default, "admin/server.ts"), "{args:?}: {default}");
        // `explicit.yml` skips the `admin` directory.
        assert!(!has(&selected, "admin/server.ts"), "{args:?}: {selected}");
    }
}

#[test]
fn a_missing_config_file_is_an_error() {
    for args in [["queues", "edges"], ["server", "routes"]] {
        let output = run(&[args[0], "--config", "no-such.yml", args[1]]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains("config file does not exist"), "{stderr}");
    }
}
