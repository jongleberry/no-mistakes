use super::{parse_msbuild_json, DotnetProjectFacts};
use std::path::Path;
use std::process::Command;

pub(in crate::codebase::dotnet) fn evaluate_project_with_program(
    project_path: &Path,
    name: &str,
    program: &str,
) -> Result<DotnetProjectFacts, String> {
    let mut command = msbuild_command(project_path, program);
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("msbuild.launches", 1);
    }
    let output = crate::invocation::probe_output(&mut command, &format!("dotnet msbuild {name}"))
        .map_err(|error| {
        if program == "dotnet" && error.kind() == std::io::ErrorKind::NotFound {
            return "dotnet executable unavailable: executable not found".to_owned();
        }
        format!("dotnet msbuild failed to start for `{name}`: {error}")
    })?;
    parse_msbuild_output(
        project_path,
        name,
        output.status.success(),
        &output.stdout,
        &output.stderr,
    )
}

pub(in crate::codebase::dotnet) fn parse_msbuild_output(
    project_path: &Path,
    name: &str,
    success: bool,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<DotnetProjectFacts, String> {
    if !success {
        return Err(format!(
            "dotnet msbuild failed for `{name}`: {}",
            failure_reason(stderr, stdout)
        ));
    }
    let stdout = String::from_utf8_lossy(stdout);
    parse_msbuild_json(project_path, &stdout)
        .ok_or_else(|| format!("dotnet msbuild output was not parseable for `{name}`"))
}

fn failure_reason(stderr: &[u8], stdout: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let stdout = String::from_utf8_lossy(stdout);
    let lines = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    lines
        .clone()
        .find(|line| line.to_ascii_lowercase().contains("error"))
        .or_else(|| lines.into_iter().next())
        .unwrap_or("nonzero exit without diagnostics")
        .to_owned()
}

pub(in crate::codebase::dotnet) fn msbuild_command(project_path: &Path, program: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args(["msbuild", "-nodeReuse:false", "-maxCpuCount:1", "-noLogo"])
        .arg(project_path)
        .arg("-getProperty:EnableDefaultItems,EnableDefaultEmbeddedResourceItems,DefaultItemExcludes,AssemblyName,RootNamespace,IsTestProject,RestoreSuccess,EnableMSTestRunner,EnableNUnitRunner,UseMicrosoftTestingPlatformRunner,TestingPlatformDotnetTestSupport,TargetFramework,TargetFrameworks,DefineConstants,ImplicitUsings,ImportDirectoryBuildProps,ImportDirectoryBuildTargets,ManagePackageVersionsCentrally,DirectoryBuildPropsPath,DirectoryBuildTargetsPath,_DirectoryBuildPropsBasePath,_DirectoryBuildPropsFile,_DirectoryBuildTargetsBasePath,_DirectoryBuildTargetsFile")
        .arg("-getItem:Compile,AdditionalFiles,Page,ApplicationDefinition,MauiXaml,ProjectReference,PackageReference,GlobalPackageReference,Using,InternalsVisibleTo")
        .env("MSBUILDDISABLENODEREUSE", "1")
        .env("DOTNET_CLI_USE_MSBUILD_SERVER", "0")
        .env("MSBUILDUSESERVER", "0")
        .env("DOTNET_CLI_RUN_MSBUILD_OUTOFPROC", "0")
        .env("DOTNET_CLI_USE_MSBUILDNOINPROCNODE", "0")
        .env_remove("MSBUILDNOINPROCNODE")
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false")
        .env("DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE", "true")
        .current_dir(project_path.parent().unwrap_or(Path::new(".")));
    command
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::{evaluate_project_with_program, msbuild_command, parse_msbuild_output};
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
}
