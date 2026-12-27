import { Worker } from "bullmq";
import { withLogging } from "logging";

new Worker("q", withLogging("trace", async (job) => {
  return send(job.data);
}));
