// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use std::path::PathBuf;
use std::process::Command;

/// Twins of `utf8` that differ only in the encoding of some MSBuild files.
const TWINS: &[&str] = &["utf8-bom", "utf16-project", "utf16-props"];

fn run(fixture: &str, without_sdk: bool, args: &[&str]) -> (Option<i32>, String, String) {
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
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn msbuild_files_with_a_byte_order_mark_match_their_utf8_twins() {
    let test = "tests/App.Tests/WidgetTests.cs";
    let cases: &[(&[&str], &str)] = &[
        (&["tests", "plan", "dotnet", "--changed-file", "shared/Shared.cs", "--json"], "Acme.Widgets.Tests"),
        (&["tests", "plan", "--changed-file", "eng/shared.props", "--json"], test),
        (&["tests", "targets", "dotnet", test, "--format", "json"], "Acme.Widgets.Tests"),
        (&["tests", "why", test, "--changed", "src/App/Widget.cs"], "Path from"),
        (&["dependents", "eng/shared.props", "--format", "json"], "Directory.Build.props"),
    ];
    for without_sdk in [true, false] {
        if !without_sdk && Command::new("dotnet").arg("--version").output().is_err() {
            continue;
        }
        for (args, expected) in cases {
            let utf8 = run("utf8", without_sdk, args);
            assert_eq!(utf8.0, Some(0), "sdk={} {args:?} {utf8:?}", !without_sdk);
            assert!(utf8.1.contains(expected), "sdk={} {args:?} {utf8:?}", !without_sdk);
            for twin in TWINS {
                assert_eq!(
                    run(twin, without_sdk, args),
                    utf8,
                    "sdk={} {twin} {args:?}",
                    !without_sdk
                );
            }
        }
    }
}
