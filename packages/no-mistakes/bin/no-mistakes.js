#!/usr/bin/env node
"use strict";

const { spawn } = require("node:child_process");
const { boundedDiagnostic } = require("../planning-impact-cli");
const { resolveNativePackage } = require("../scripts/native-package");

const VALUE_OPTIONS = new Set([
  "--timeout",
  "--invocation-timeout-ms",
  "--lock-timeout",
  "--jobs",
  "--profile",
  "-j",
]);
const FLAG_OPTIONS = new Set(["--fail-on-lock"]);
const INLINE_VALUE_OPTION =
  /^(?:--(?:timeout|invocation-timeout-ms|lock-timeout|jobs|profile)=|-j)/u;

function firstSubcommand(argv) {
  const index = firstSubcommandIndex(argv);
  return index === undefined ? undefined : argv[index];
}

function firstSubcommandIndex(argv) {
  for (let index = 0; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--") return undefined;
    if (VALUE_OPTIONS.has(value)) {
      index += 1;
      continue;
    }
    if (FLAG_OPTIONS.has(value) || INLINE_VALUE_OPTION.test(value)) {
      continue;
    }
    return index;
  }
  return undefined;
}

function planningImpactArgs(argv) {
  const index = firstSubcommandIndex(argv);
  return [...argv.slice(0, index), ...argv.slice(index + 1)];
}

function launchNative(
  argv,
  spawnFn = spawn,
  io = process,
  kill = process.kill,
  resolve = resolveNativePackage,
  loadAddon = require,
) {
  let resolved;
  try {
    resolved = resolve();
  } catch (error) {
    io.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    io.exitCode = 1;
    return undefined;
  }
  if (resolved.addonPath && spawnFn === spawn) {
    try {
      const addon = loadAddon(resolved.addonPath);
      if (typeof addon.runCli === "function") {
        return Promise.resolve(addon.runCli(["no-mistakes", ...argv], true)).then(
          (code) => {
            io.exitCode = code;
          },
          (error) => {
            io.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
            io.exitCode = 1;
          },
        );
      }
    } catch (error) {
      if (!resolved.cliPath) {
        io.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
        io.exitCode = 1;
        return undefined;
      }
    }
  }
  if (!resolved.cliPath) {
    io.stderr.write("Native package did not provide a CLI entrypoint.\n");
    io.exitCode = 1;
    return undefined;
  }
  const child = spawnFn(resolved.cliPath, argv, { stdio: "inherit" });
  child.on("error", (error) => {
    io.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    io.exitCode = 1;
  });
  child.on("exit", (code, signal) => {
    if (signal) kill(process.pid, signal);
    else io.exitCode = code === null ? 1 : code;
  });
  return child;
}

async function main(
  argv = process.argv.slice(2),
  {
    io = process,
    launchNativeFn = launchNative,
    runPlanning = (args, planningIo) =>
      require("../planning-impact-cli").main(args, process.cwd(), planningIo),
  } = {},
) {
  if (firstSubcommand(argv) === "planning-impact") {
    try {
      await runPlanning(planningImpactArgs(argv), io);
    } catch (error) {
      io.stderr.write(boundedDiagnostic(error));
      io.exitCode = 1;
    }
  } else {
    await launchNativeFn(argv);
  }
}

function runIfMain(mainModule, current, start) {
  if (mainModule === current) return start();
}

runIfMain(require.main, module, main);

module.exports = { firstSubcommand, launchNative, main, planningImpactArgs, runIfMain };
