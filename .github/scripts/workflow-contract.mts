import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";

function workflowJob(workflow, name) {
  const body = workflow.split(`\n  ${name}:\n`)[1]?.split(/\n  [a-z][a-z-]*:\n/)[0];
  if (!body) throw new Error(`workflow must retain the ${name} job`);
  return body;
}
function readWorkflow(file) {
  const { parse } = createRequire(import.meta.url)("yaml");
  return parse(readFileSync(file, "utf8"));
}

function workflowGateCommand(job) {
  const run = job.match(/^ {8}run: node (\.github\/scripts\/[\w.-]+\.mts)$/m)?.[1];
  if (run) {
    return [process.execPath, [path.resolve(import.meta.dirname, "../..", run)]];
  }
  const script = job.split("        run: |\n")[1].replace(/^          /gm, "");
  return ["bash", ["-eu", "-c", script]];
}

function bunTestCiViolations(workflow) {
  const violations = [];
  for (const [jobId, job] of Object.entries(workflow.jobs ?? {})) {
    const steps = Array.isArray(job.steps) ? job.steps : [];
    const installs = steps.flatMap((step, index) =>
      step.uses?.startsWith("oven-sh/setup-bun@") && String(step.with?.["bun-version"]) === "1.5.0"
        ? [index]
        : [],
    );
    for (const [index, step] of steps.entries()) {
      if (typeof step.run !== "string" || !step.run.includes("pnpm run test:ci")) continue;
      if (installs.some((install) => install < index)) continue;
      const reason = installs.length === 0 ? "missing-bun-1.5.0" : "bun-installed-after-test";
      violations.push(`${jobId} step ${index + 1}: ${reason}`);
    }
  }
  return violations;
}

export { workflowJob, readWorkflow, workflowGateCommand, bunTestCiViolations };
