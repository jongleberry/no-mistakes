// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

type Output = (Option<i32>, String, String);
type CaseOutputs = (Output, Vec<Output>);
type SharedCaseOutputs = Vec<Mutex<Option<CaseOutputs>>>;

/// Twins of `utf8` that differ only in the encoding of some files.
const TWINS: &[&str] = &[
    "utf8-bom",
    "utf16-project",
    "utf16-props",
    "latin1-msbuild",
    "latin1-source",
    "utf16-source",
];

fn run(fixture: &str, without_sdk: bool, args: &[&str]) -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/dotnet-encoding")
        .join(fixture);
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    if without_sdk {
        command.env("PATH", "");
    }
    let output = command.args(args).arg("--root").arg(&root).output().unwrap();
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        // Another run on this machine can hold the invocation lock.
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .filter(|line| !line.starts_with("waiting for lock held by "))
            .collect(),
    )
}

#[test]
fn dotnet_files_in_other_encodings_match_their_utf8_twins() {
    let test = "tests/App.Tests/WidgetTests.cs";
    let cases: &[(&[&str], &str)] = &[
        (&["tests", "plan", "dotnet", "--full-suite-threshold=off", "--changed-file", "shared/Shared.cs", "--json"], "Acme.Widgets.Tests"),
        (&["tests", "plan", "--full-suite-threshold=off", "--changed-file", "eng/shared.props", "--json"], test),
        (&["tests", "targets", "dotnet", test, "--format", "json"], "Acme.Widgets.Tests"),
        (&["tests", "why", test, "--changed", "src/App/Widget.cs"], "Path from"),
        (&["dependents", "eng/shared.props", "--format", "json"], "Directory.Build.props"),
        (&["dependents", "src/App/Widget.cs", "--format", "json"], test),
        (&["call-sites", "src/App/Widget.cs", "Widget", "--format", "json"], test),
        (&["symbols", test, "--include", "both", "--format", "json"], "\"System\""),
    ];
    for without_sdk in [true, false] {
        if !without_sdk && Command::new("dotnet").arg("--version").output().is_err() {
            continue;
        }
        let next_case = AtomicUsize::new(0);
        let outputs: SharedCaseOutputs =
            (0..cases.len()).map(|_| Mutex::new(None)).collect();
        let workers = std::thread::available_parallelism()
            .map_or(2, usize::from)
            .clamp(2, 4)
            .min(cases.len());
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let index = next_case.fetch_add(1, Ordering::Relaxed);
                    if index >= cases.len() {
                        break;
                    }
                    let (args, _) = cases[index];
                    let utf8 = run("utf8", without_sdk, args);
                    let twins = TWINS
                        .iter()
                        .map(|twin| run(twin, without_sdk, args))
                        .collect();
                    *outputs[index].lock().unwrap_or_else(|e| e.into_inner()) =
                        Some((utf8, twins));
                });
            }
        });
        for (index, (args, expected)) in cases.iter().enumerate() {
            let (utf8, twins) = outputs[index]
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
                .unwrap();
            assert_eq!(utf8.0, Some(0), "sdk={} {args:?} {utf8:?}", !without_sdk);
            assert!(utf8.1.contains(expected), "sdk={} {args:?} {utf8:?}", !without_sdk);
            for (twin, output) in TWINS.iter().zip(twins) {
                assert_eq!(output, utf8, "sdk={} {twin} {args:?}", !without_sdk);
            }
        }
    }
}
