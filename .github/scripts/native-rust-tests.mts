import { spawnSync } from "node:child_process";
import path from "node:path";

function profileArgs(platform, pkg = "no-mistakes-core") {
  return platform === "macOS"
    ? [
        "--config",
        `profile.dev.package.${pkg}.codegen-units=64`,
        "--config",
        `profile.test.package.${pkg}.codegen-units=64`,
      ]
    : [];
}

function targets(platform) {
  if (platform === "Windows")
    return [
      { selector: ["--test", "windows_invocation"], cases: [[]] },
      {
        selector: ["--test", "windows_job_object"],
        cases: [["--", "--test-threads=1"]],
      },
    ];
  if (platform === "macOS") return [{ selector: ["--test", "macos_invocation"], cases: [[]] }];
  throw new Error(`unsupported native test platform: ${platform}`);
}

function commands(mode, platform) {
  const selected = targets(platform);
  const base = ["test", "--locked", "-p", "no-mistakes-invocation"];
  if (mode === "build" || mode === "archive-build")
    return selected.map(({ selector }) => [
      ...base,
      "--no-run",
      "--timings",
      "--verbose",
      ...(mode === "archive-build" ? ["--message-format=json-render-diagnostics"] : []),
      ...selector,
    ]);
  if (mode === "run")
    return selected.flatMap(({ selector, cases }) =>
      cases.map((args) => [...base, ...selector, ...args]),
    );
  throw new Error("usage: native-rust-tests.mts <build|run>");
}

function buildInvocation(argv = process.argv, env = process.env) {
  const archive = argv[2] === "--archive-tests";
  const testBuild = argv[2] === "--tests" || archive;
  const args = testBuild
    ? commands(archive ? "archive-build" : "build", env.RUNNER_OS)[Number(argv[3])]
    : [
        "build",
        ...profileArgs(env.RUNNER_OS),
        "--locked",
        "-p",
        "no-mistakes",
        "-p",
        "no-mistakes-napi",
        "--timings",
        "--verbose",
        "--message-format=json-render-diagnostics",
      ];
  if (!args) throw new Error("expected a native test target index");
  return {
    directory: path.resolve(
      testBuild
        ? `target/native-test-build-diagnostics/${Number(argv[3])}`
        : "target/native-build-diagnostics",
    ),
    args,
  };
}

function main(mode) {
  for (const [index, args] of commands(mode, process.env.RUNNER_OS).entries()) {
    console.log(`cargo ${args.join(" ")}`);
    const result =
      mode === "build"
        ? spawnSync(
            process.execPath,
            [path.join(import.meta.dirname, "build-native.mts"), "--tests", String(index)],
            { stdio: "inherit", env: process.env },
          )
        : spawnSync("cargo", args, { stdio: "inherit", env: process.env });
    if (result.error) throw result.error;
    if (result.status !== 0) return result.status ?? 1;
  }
  return 0;
}

if (import.meta.main) {
  try {
    if (process.argv.length !== 3) throw new Error("usage: native-rust-tests.mts <build|run>");
    process.exitCode = main(process.argv[2]);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
export { targets, commands, buildInvocation, profileArgs };
