import { readFileSync } from "node:fs";
import path from "node:path";
import vm from "node:vm";

// tests-gate.mts stays one self-contained script: the gate job checks out only that file. Tests
// about its answer run its source here; a few CLI runs cover the process itself.
const file = path.join(import.meta.dirname, "../tests-gate.mts");
const script = new vm.Script(readFileSync(file, "utf8"), { filename: file });

export function runTestsGateScript(env) {
  const errors = [];
  const sandbox = { env, exitCode: 0 };
  script.runInNewContext({
    process: sandbox,
    console: { error: (message) => errors.push(`${message}\n`) },
  });
  return { status: sandbox.exitCode, stderr: errors.join("") };
}
