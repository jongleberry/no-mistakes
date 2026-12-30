//! Verifies 20,000-operand expression chains and 5,000-segment member chains succeed without `RUST_MIN_STACK`.

use std::path::Path;
use std::process::Command;

const CHAIN_OPERANDS: usize = 20_000;
const MEMBER_CHAIN_SEGMENTS: usize = 5_000;

struct Case {
    file: &'static str,
    requires_dep: bool,
    content: String,
}

fn operator_chain(op: &str, with_require: bool) -> String {
    let mut out = String::from("const a = 1;\nexport const v = ");
    for index in 0..CHAIN_OPERANDS {
        if index > 0 {
            out.push(' ');
            out.push_str(op);
            out.push(' ');
        }
        out.push('a');
    }
    if with_require {
        out.push(' ');
        out.push_str(op);
        out.push_str(" require(\"./dep\")");
    }
    out.push_str(";\n");
    out
}

fn member_chain() -> String {
    let mut out = String::from("declare const a: any;\nexport const v = a");
    for _ in 0..MEMBER_CHAIN_SEGMENTS {
        out.push_str(".p");
    }
    out.push_str(";\n");
    out
}

fn operator_cases() -> Vec<Case> {
    vec![
        Case {
            file: "and-plain.ts",
            requires_dep: false,
            content: operator_chain("&&", false),
        },
        Case {
            file: "and-require.ts",
            requires_dep: true,
            content: operator_chain("&&", true),
        },
        Case {
            file: "or-plain.ts",
            requires_dep: false,
            content: operator_chain("||", false),
        },
        Case {
            file: "or-require.ts",
            requires_dep: true,
            content: operator_chain("||", true),
        },
        Case {
            file: "nullish-plain.ts",
            requires_dep: false,
            content: operator_chain("??", false),
        },
        Case {
            file: "nullish-require.ts",
            requires_dep: true,
            content: operator_chain("??", true),
        },
        Case {
            file: "add-plain.ts",
            requires_dep: false,
            content: operator_chain("+", false),
        },
        Case {
            file: "add-require.ts",
            requires_dep: true,
            content: operator_chain("+", true),
        },
    ]
}

fn write_repo(root: &Path, cases: &[Case]) {
    std::fs::write(root.join("dep.ts"), "export const dep = 1;\n").unwrap();
    std::fs::write(
        root.join("package.json"),
        "{\"name\":\"deep-chains-test\",\"private\":true}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("tsconfig.json"),
        "{\"compilerOptions\":{\"target\":\"ES2022\",\"module\":\"CommonJS\",\"moduleResolution\":\"node\"}}\n",
    )
    .unwrap();
    for case in cases {
        std::fs::write(root.join(case.file), &case.content).unwrap();
    }
}

fn run_dependencies(root: &Path, lock_dir: &Path, files: &[&str]) -> serde_json::Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.arg("dependencies");
    command.args(files);
    command
        .args(["--root"])
        .arg(root)
        .args(["--timeout", "0", "--lock-timeout", "0", "--format", "json"])
        .env_remove("RUST_MIN_STACK")
        .env_remove("CARGO_BIN_EXE_no-mistakes")
        .env("RAYON_NUM_THREADS", "4")
        .env("NO_MISTAKES_LOCK_DIR", lock_dir);
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "files={files:?} status={:?}\nstdout={}\nstderr={}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn dep_paths(report: &serde_json::Value) -> Vec<&str> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect()
}

#[test]
fn deep_operator_and_member_chains_succeed_without_rust_min_stack() {
    let repo = tempfile::tempdir().unwrap();
    let member_repo = tempfile::tempdir().unwrap();
    let lock_dir = tempfile::tempdir().unwrap();
    let cases = operator_cases();
    write_repo(repo.path(), &cases);

    for case in &cases {
        let report = run_dependencies(repo.path(), lock_dir.path(), &[case.file]);
        let files = dep_paths(&report);
        if case.requires_dep {
            assert_eq!(files, vec!["dep.ts"], "{}", case.file);
        } else {
            assert!(files.is_empty(), "{}: unexpected {files:?}", case.file);
        }
    }

    let all_files: Vec<&str> = cases.iter().map(|case| case.file).collect();
    let report = run_dependencies(repo.path(), lock_dir.path(), &all_files);
    assert_eq!(dep_paths(&report), vec!["dep.ts"]);

    let member_cases = [Case {
        file: "member-chain.ts",
        requires_dep: false,
        content: member_chain(),
    }];
    write_repo(member_repo.path(), &member_cases);
    let member_report = run_dependencies(member_repo.path(), lock_dir.path(), &["member-chain.ts"]);
    assert!(dep_paths(&member_report).is_empty());
}
