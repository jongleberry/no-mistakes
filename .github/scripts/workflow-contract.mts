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

export { workflowJob, readWorkflow, workflowGateCommand };
