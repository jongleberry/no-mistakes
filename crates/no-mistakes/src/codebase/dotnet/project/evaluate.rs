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
