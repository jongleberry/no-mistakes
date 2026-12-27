import { Worker } from "bullmq";
import { withLogging } from "logging";

new Worker("q", withLogging("trace", async (job) => {
  if (job.name === "send-email") return send(job.data);
}));
