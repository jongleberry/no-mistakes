import { Worker } from "bullmq";
import * as reportProcessors from "./reports/processors";
import * as auditProcessors from "./audits/processors";

async function handleReport(job: { name: string }) {
  return reportProcessors[job.name]();
}

const auditRegistry = { ...auditProcessors };

new Worker("reports", handleReport);
new Worker("audits", async (job) => auditRegistry[job.name]());
