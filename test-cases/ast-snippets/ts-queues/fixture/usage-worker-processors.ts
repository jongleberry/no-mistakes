import * as alpha from "./alpha/processors";
import * as beta from "./beta/processors";
import type * as typesOnly from "./types/processors";
import * as helpers from "./helpers";
import { Worker } from "bullmq";
import { importedHandler } from "./handlers";

function declared(job: { name: keyof typeof beta }) {
  return alpha[job.name]();
}
const constant = async (job: any) => beta[job.name]();
function relay(job: any) {
  return relayAgain(job);
}
function relayAgain(job: any) {
  return job.retry ? relay(job) : beta[job.name]();
}
const registry = { alpha, beta };
const { run: destructured } = alpha;
let reassigned = async (job: any) => alpha[job.name]();
reassigned = importedHandler;

new Worker("inline", async (job) => alpha[job.name]());
new Worker("declared", declared);
new Worker("constant", constant);
new Worker("helper", async (job) => relay(job));
new Worker("member", alpha.run);
new Worker("factory", importedHandler(beta));
new Worker("registry", async (job) => registry[job.data.kind][job.name]());
new Worker("destructured", destructured);
new Worker("nested", async () => {
  new Worker("inner", async (job) => beta[job.name]());
  await alpha.run();
});
new Worker("imported", importedHandler);
new Worker("reassigned", reassigned);
new Worker("parameter", async (job, lock: typeof typesOnly) => helpers[job.name](lock));
new Worker("path", "./sandboxed.js");
new Worker("manual");
