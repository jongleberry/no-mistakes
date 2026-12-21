use super::{parse_msbuild_output, DotnetProjectFacts, SourceStore};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub(in crate::codebase::dotnet) fn evaluate_project_with_program(
    project_path: &Path,
    name: &str,
    program: &str,
    sources: Option<&SourceStore>,
) -> Result<DotnetProjectFacts, String> {
    let mut command = msbuild_command(project_path, program);
    let output =
        crate::invocation::probe_output(&mut command, Duration::from_secs(5)).map_err(|error| {
            if error.kind() == std::io::ErrorKind::TimedOut {
                let warning =
                    format!("dotnet msbuild timed out for `{name}`; using static project analysis");
                if let Some(store) = sources {
                    store.record_msbuild_timeout(&warning);
                }
                warning
            } else {
                format!("dotnet msbuild failed to start for `{name}`: {error}")
            }
        })?;
    parse_msbuild_output(
        project_path,
        name,
        output.status.success(),
        &output.stdout,
        &output.stderr,
    )
}

pub(in crate::codebase::dotnet) fn msbuild_command(project_path: &Path, program: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args(["msbuild", "-nodeReuse:false", "-maxCpuCount:1", "-noLogo"])
        .arg(project_path)
        .arg("-getProperty:AssemblyName,RootNamespace,IsTestProject,TargetFramework,TargetFrameworks,DefineConstants,ImplicitUsings,ImportDirectoryBuildProps,ImportDirectoryBuildTargets,ManagePackageVersionsCentrally,DirectoryBuildPropsPath,DirectoryBuildTargetsPath,_DirectoryBuildPropsBasePath,_DirectoryBuildPropsFile,_DirectoryBuildTargetsBasePath,_DirectoryBuildTargetsFile")
        .arg("-getItem:Compile,ProjectReference,PackageReference,GlobalPackageReference,Using,InternalsVisibleTo")
        .env("MSBUILDDISABLENODEREUSE", "1")
        .env("DOTNET_CLI_USE_MSBUILD_SERVER", "0")
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false")
        .env("DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE", "true")
        .current_dir(project_path.parent().unwrap_or(Path::new(".")));
    command
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use crate::codebase::dotnet::project::{
        evaluate_project_with_program, msbuild_command, parse_msbuild_output,
    };
    use crate::codebase::dotnet::tests::fixture;
    use std::path::Path;

    fn app_project() -> std::path::PathBuf {
        crate::config::resolve(&fixture(), Path::new("dotnet-clients/src/App/App.csproj"))
    }

    #[test]
    fn msbuild_evaluation_reports_start_status_and_parse_failures() {
        let project_path = app_project();
        let start_error = evaluate_project_with_program(
            &project_path,
            "app",
            "/definitely-missing-no-mistakes-dotnet",
            None,
        )
        .expect_err("missing msbuild executable must fail");
        assert!(start_error.contains("dotnet msbuild failed to start for `app`"));

        let status_error = parse_msbuild_output(
            &project_path,
            "app",
            false,
            b"",
            b"synthetic msbuild failure\n",
        )
        .expect_err("failed msbuild status must fail");
        assert_eq!(
            status_error,
            "dotnet msbuild failed for `app`: synthetic msbuild failure"
        );

        let parse_error = parse_msbuild_output(&project_path, "app", true, b"banner only", b"")
            .expect_err("unparseable successful output must fail");
        assert_eq!(
            parse_error,
            "dotnet msbuild output was not parseable for `app`"
        );
    }

    #[test]
    fn msbuild_command_uses_the_configured_project_directory() {
        let project_path = app_project();
        let command = msbuild_command(&project_path, "dotnet");

        assert_eq!(command.get_current_dir(), project_path.parent());
        assert!(command
            .get_args()
            .any(|arg| arg == std::ffi::OsStr::new("-nodeReuse:false")));
        assert_eq!(
            msbuild_command(Path::new("/"), "dotnet").get_current_dir(),
            Some(Path::new("."))
        );
    }

    #[test]
    fn later_projects_use_static_analysis_after_a_timeout() {
        use crate::codebase::ts_source::{FileInventory, SourceStore};
        let sources = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&[])));
        sources.record_msbuild_timeout("first timeout");
        let result = sources.msbuild_project(Path::new("Other.csproj"), "other", || {
            panic!("a stalled SDK must not consume a separate budget per project")
        });
        let warning = result.unwrap_err();
        assert!(warning.contains("static project analysis for `other`"));
        assert_eq!(
            sources.msbuild_timeout_warnings(),
            ["first timeout".to_owned(), warning]
        );
    }
}
